//! One daemon session per stage: prompt, launch, wait, reply validation, one repair, scope check.

use super::agent_job_builder::build_agent_job;
use super::external_session::{external_attempts, ExternalSpec};
use super::reply::{read_reply, repair_instruction, REPLY_FILE};
use super::scope_guard;
use super::state::{merge_usage, RunControl, RunStore};
use super::NativeDeps;
use crate::models::awaited_session::AwaitedSession;
use crate::models::constants::native_permissions::REFUSED_OVERRIDE;
use crate::models::enums::scope_consequence::ScopeConsequence;
use crate::models::enums::session_outcome::SessionOutcome;
use crate::models::scope_verdict::ScopeVerdict;
use crate::models::session_job::SessionJob;
use crate::models::session_run::SessionRun;
use aidp_agents::models::constants::routing::AUTO_PROVIDER;
use aidp_agents::models::enums::permission_mode::PermissionMode;
use aidp_agents::{resolve::resolve_provider, ResolveRequest, RouteKind, RouteRequest};
use aidp_core::cost::PriceTable;
use aidp_core::domain_error::DomainError;
use aidp_core::models::constants::autonomy::AUTONOMY_PREAMBLE_V1;
use aidp_core::models::constants::cost::UNKNOWN_TIER;
use aidp_core::models::prompt_form::PromptForm;
use aidp_core::models::{
    enums::{complexity_bucket::ComplexityBucket, usage_source::UsageSource},
    run_state::{StageState, StageUsage},
};
use aidp_core::prompt::build_prompt_text_with_form;
use aidp_core::scope;
use aidp_core::tokens::TokenUsage;
use aidp_core::{models::pipeline::Pipeline, pipeline};
use aidp_gateway_base::models::constants::agent_jobs::{
    ENV_DISABLE_ADVISOR, ENV_DISABLE_ADVISOR_ENABLED, REPAIR_HEADING, RESUME_HEADING,
    RESUME_INSTRUCTION,
};
use aidp_gateway_base::models::constants::session_profile::AUTONOMOUS_ENABLED;
use aidp_gateway_base::models::enums::agent_executor::AgentExecutor;
use aidp_gateway_base::models::enums::workspace_kind::WorkspaceKind;
use aidp_gateway_base::models::enums::{
    engine::Engine, origin_kind::OriginKind, session_status::SessionStatus,
};
use aidp_gateway_base::models::native_run_view::NativeRunView;
use aidp_gateway_base::models::workspace_request::WorkspaceRequest;
use aidp_gateway_base::models::{
    launch::Launch, origin::Origin, session_record::SessionRecord, start_request::StartRequest,
};
use aidp_util::env::AUTONOMOUS_ENV;
use aidp_util::env::{RUN_ENV as ENV_RUN, STAGE_ENV as ENV_STAGE};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::warn;

const LAUNCH_RETRY_FIRST: Duration = Duration::from_millis(500);
const LAUNCH_RETRY_MAX: Duration = Duration::from_secs(5);
const BUDGET_WAIT: Duration = Duration::from_secs(2);
const LAST_TEXT_TAIL: usize = 300;
/// Appended to the failure of a stage whose first provider ran out of quota and whose relaunch failed too.
const FALLBACK_NOTE: &str = " (relaunched once after a quota error on the first provider)";
const PERSONA_HEADING: &str = "## Role persona\n\n";

/// Launches and supervises the sessions of one run.
pub struct Dispatcher {
    deps: Arc<NativeDeps>,
    store: Arc<RunStore>,
    pipe: Arc<Pipeline>,
    control: Arc<RunControl>,
}

/// `prompt` closed by the note of a resumed session, added once.
pub(super) fn with_resume_note(prompt: &str) -> String {
    if prompt.ends_with(RESUME_INSTRUCTION) {
        prompt.to_string()
    } else {
        format!("{prompt}{RESUME_HEADING}{RESUME_INSTRUCTION}")
    }
}

/// The directory the run state gives `stage`, else `<run_dir>/<stage>`.
pub fn stage_dir(run_dir: &Path, stages: &[StageState], stage: &str) -> PathBuf {
    stages
        .iter()
        .find(|state| state.name == stage)
        .map(|state| state.stage_dir.clone())
        .unwrap_or_else(|| run_dir.join(stage))
}

/// What a scope verdict does to a stage: a read-only stage that completed and whose stray writes
/// were all restored only warns; any other violation fails the stage.
pub fn scope_consequence(
    verdict: &ScopeVerdict,
    completed: bool,
    repo_writes_allowed: bool,
) -> ScopeConsequence {
    if verdict.is_clean() {
        return ScopeConsequence::Clean;
    }
    let paths = verdict.violations.join(", ");
    let all_restored = verdict
        .violations
        .iter()
        .all(|path| verdict.restored.contains(path));
    if completed && all_restored && !repo_writes_allowed {
        return ScopeConsequence::Warned(format!(
            "read-only stage wrote outside its scope (restored, outcome kept): {paths}"
        ));
    }
    ScopeConsequence::Failed(format!("wrote outside its scope (restored): {paths}"))
}

/// True when claude reported another permission mode than the preferred one that was asked.
pub fn permission_refused(asked: PermissionMode, observed: Option<&str>) -> bool {
    asked == PermissionMode::STAGE_PREFERRED && observed.is_some_and(|mode| !asked.is_named(mode))
}

fn requested_permission_mode(requested: Option<&str>) -> anyhow::Result<Option<PermissionMode>> {
    requested
        .map(|requested| {
            aidp_gateway_sessions::sessions::validate_permission_mode(requested)?;
            PermissionMode::parse(requested).ok_or_else(|| anyhow::anyhow!(REFUSED_OVERRIDE))
        })
        .transpose()
}

/// The mode the stages of a run must run in; a headless run always names one, never `default`.
fn requested_stage_mode(
    requested: Option<&str>,
    headless: bool,
) -> anyhow::Result<Option<PermissionMode>> {
    let requested = requested_permission_mode(requested)?;
    Ok(if headless {
        Some(PermissionMode::headless(requested))
    } else {
        requested
    })
}

/// Directories a stage session may use: the run directory, plus the vault root for a headless run.
pub fn stage_add_dirs(run_dir: &Path, vault_root: Option<&Path>, headless: bool) -> Vec<PathBuf> {
    let mut directories = vec![run_dir.to_path_buf()];
    if headless {
        directories.extend(vault_root.map(Path::to_path_buf));
    }
    directories
}

fn explicit_permission_refused(asked: PermissionMode, observed: Option<&str>) -> bool {
    observed.is_some_and(|mode| !asked.is_named(mode))
}

/// What to append to a failure reason when claude ran a session under another mode than asked.
pub fn permission_note(asked: PermissionMode, observed: Option<&str>) -> String {
    match observed {
        Some(mode) if !asked.is_named(mode) => format!(
            " (claude ran the session in `{mode}` permission mode instead of `{}`: check the permission policy that applies to claude)",
            asked.as_wire_str()
        ),
        _ => String::new(),
    }
}

/// Environment switch that makes a launched session run under the autonomous profile.
pub fn autonomous_env() -> BTreeMap<String, String> {
    BTreeMap::from([(AUTONOMOUS_ENV.to_string(), AUTONOMOUS_ENABLED.to_string())])
}

/// Directory a session works in: the job's own (an isolated task worktree) or the run workspace.
pub fn session_workspace<'a>(job: Option<&'a Path>, run: &'a Path) -> &'a Path {
    job.unwrap_or(run)
}

/// Environment of a stage session: its run and stage, the advisor turned off, plus the autonomous
/// switch when the run is.
pub fn session_env(run_id: &str, stage: &str, autonomous: bool) -> BTreeMap<String, String> {
    let mut env = BTreeMap::from([
        (ENV_RUN.to_string(), run_id.to_string()),
        (ENV_STAGE.to_string(), stage.to_string()),
        (
            ENV_DISABLE_ADVISOR.to_string(),
            ENV_DISABLE_ADVISOR_ENABLED.to_string(),
        ),
    ]);
    if autonomous {
        env.extend(autonomous_env());
    }
    env
}

/// Token usage and cost of a finished session, `None` when the provider reported no tokens.
pub fn usage_of(record: &SessionRecord) -> Option<StageUsage> {
    let tokens = record.usage.as_ref()?;
    let counted = TokenUsage {
        input_tokens: tokens.input,
        output_tokens: tokens.output,
        cache_creation_input_tokens: tokens.cache_create,
        cache_read_input_tokens: tokens.cache_read,
        ..TokenUsage::default()
    };
    Some(priced_usage(
        &counted,
        record.model.as_deref(),
        record.cost_usd,
    ))
}

/// The usage of `counted` tokens costed by the provider-reported cost, else by the tier of `model`.
/// `pricing_version` is set only when the price grid produced the cost.
pub fn priced_usage(
    counted: &TokenUsage,
    model: Option<&str>,
    reported_cost: Option<f64>,
) -> StageUsage {
    let prices = PriceTable::from_env_or_embedded();
    let tier = model
        .map(|id| prices.tier_key(id))
        .filter(|tier| *tier != UNKNOWN_TIER);
    let gridded = tier.filter(|_| reported_cost.is_none());
    let cost_usd = match (reported_cost, gridded) {
        (Some(reported), _) => Some(reported),
        (None, Some(tier)) => Some(prices.cost_usd(tier, counted, None)),
        (None, None) => None,
    };
    StageUsage {
        input: counted.input_tokens,
        output: counted.output_tokens,
        cache_creation: counted.cache_creation_input_tokens,
        cache_read: counted.cache_read_input_tokens,
        model: model.map(str::to_string),
        bucket: ComplexityBucket::default(),
        cost_usd,
        pricing_version: gridded.map(|_| prices.pricing_version().to_string()),
        source: UsageSource::Jsonl,
        ..StageUsage::default()
    }
}

/// What is left of the run cap once `spent` is paid, `None` without a cap; an error once it is used up.
pub fn remaining_budget(cap: Option<f64>, spent: f64) -> Result<Option<f64>, DomainError> {
    let Some(cap) = cap.filter(|cap| *cap > 0.0) else {
        return Ok(None);
    };
    if spent >= cap {
        return Err(DomainError::Conflict(format!(
            "run budget of {cap} USD is used up ({spent:.2} USD spent)"
        )));
    }
    Ok(Some(cap - spent))
}

pub fn add_usage(total: Option<StageUsage>, extra: Option<StageUsage>) -> Option<StageUsage> {
    match extra {
        Some(more) => Some(merge_usage(total, &more)),
        None => total,
    }
}

impl Dispatcher {
    pub fn new(
        deps: Arc<NativeDeps>,
        store: Arc<RunStore>,
        pipe: Arc<Pipeline>,
        control: Arc<RunControl>,
    ) -> Self {
        Dispatcher {
            deps,
            store,
            pipe,
            control,
        }
    }

    /// The file-form prompt of `stage`, preceded by the persona of its role.
    pub fn stage_prompt(
        &self,
        stage: &aidp_core::models::stage_spec::StageSpec,
    ) -> anyhow::Result<String> {
        let state = self.store.state();
        let base = build_prompt_text_with_form(&self.pipe, &state, &stage.name, PromptForm::File)?;
        let prompt = match self.persona(stage.agent.as_str()) {
            Some(persona) => format!("{PERSONA_HEADING}{persona}\n\n{base}"),
            None => base,
        };
        Ok(if state.autonomous {
            format!("{AUTONOMY_PREAMBLE_V1}\n\n{prompt}")
        } else {
            prompt
        })
    }

    fn persona(&self, role: &str) -> Option<String> {
        let file = aidp_core::toolset::registry_dir()?.join(format!("{role}.md"));
        std::fs::read_to_string(file).ok()
    }

    /// Directory of the stage in the vault, from the run state.
    pub fn stage_dir(&self, stage: &str) -> PathBuf {
        self.store.stage_dir(stage)
    }

    /// Runs the job: launch, wait, validate the reply, relaunch once to repair it, check the scope.
    pub fn run_job(&self, job: &SessionJob) -> anyhow::Result<SessionRun> {
        let started = Instant::now();
        let view = self.store.view();
        let external = view.request.agent_executor == AgentExecutor::External;
        let workspace = view.workspace;
        let exempt = self.store.write_exemption();
        let baseline = job
            .guard_scope
            .then(|| scope_guard::snapshot(&workspace, self.deps.git.as_ref(), exempt.as_deref()))
            .transpose()?;
        std::fs::create_dir_all(&job.reply_dir)?;
        let mut run = if external {
            self.run_external(job)?
        } else {
            let _ = std::fs::remove_file(job.reply_dir.join(REPLY_FILE));
            self.run_attempts(job)?
        };
        if let Some(baseline) =
            baseline.filter(|_| !matches!(run.outcome, SessionOutcome::Cancelled))
        {
            match self.scope_check(job, &baseline, &workspace, &run.outcome)? {
                ScopeConsequence::Clean => {}
                ScopeConsequence::Warned(note) => {
                    warn!(run = %view.run_id, stage = %job.label, "{note}");
                }
                ScopeConsequence::Failed(reason) => run.outcome = SessionOutcome::Failed(reason),
            }
        }
        run.duration_ms = started.elapsed().as_millis() as u64;
        Ok(run)
    }

    /// Hands the session to a host as an agent job and waits for its verdict.
    fn run_external(&self, job: &SessionJob) -> anyhow::Result<SessionRun> {
        let view = self.store.view();
        let provider = self.external_provider(job, &view)?;
        let skill_roots = aidp_core::skills::default_search_paths();
        let template = build_agent_job(
            job,
            &self.with_resume_note(job),
            &view,
            &self.pipe,
            &self.store.state(),
            &provider,
            &skill_roots,
        );
        let attach = |session_id: &str| self.store.attach_session(&job.label, session_id);
        external_attempts(
            &self.control.board,
            &self.control,
            &attach,
            ExternalSpec {
                run_dir: &view.run_dir,
                label: &job.label,
                template,
            },
        )
    }

    fn run_attempts(&self, job: &SessionJob) -> anyhow::Result<SessionRun> {
        let mut usage: Option<StageUsage> = None;
        let mut prompt = self.with_resume_note(job);
        let mut repair: Option<(String, String)> = None;
        let finish = |outcome: SessionOutcome, usage: Option<StageUsage>| SessionRun {
            outcome,
            usage,
            duration_ms: 0,
        };
        let mut fell_back = false;
        for repairing in [false, true] {
            let resumed = repair.take();
            let mut attempted = self.run_attempt(job, &prompt, resumed, &mut usage)?;
            let exhausted = attempted
                .as_ref()
                .filter(|awaited| awaited.record.status == SessionStatus::Failed)
                .filter(|awaited| self.deps.sessions.take_quota_failure(&awaited.record.id))
                .map(|awaited| awaited.record.clone());
            if let Some(exhausted) = exhausted.filter(|_| !fell_back) {
                warn!(
                    session = exhausted.id,
                    provider = exhausted.provider.as_deref().unwrap_or_default(),
                    "stage session ended on a quota error; relaunching on the next provider of its chain"
                );
                fell_back = true;
                usage = add_usage(usage.take(), usage_of(&exhausted));
                attempted = self.run_session(job, &prompt, None, &mut usage)?;
            }
            let Some(awaited) = attempted else {
                return Ok(finish(SessionOutcome::Cancelled, usage));
            };
            let record = &awaited.record;
            usage = add_usage(usage.take(), usage_of(record));
            match record.status {
                SessionStatus::Cancelled => {
                    return Ok(finish(SessionOutcome::Cancelled, usage));
                }
                SessionStatus::Done => {}
                other => {
                    let text = record.last_text.as_deref().unwrap_or_default();
                    let reason = format!(
                        "session {}: {}{}{}",
                        other.as_str(),
                        aidp_util::text::tail(text, LAST_TEXT_TAIL),
                        permission_note(awaited.asked_mode, awaited.observed_mode.as_deref()),
                        if fell_back { FALLBACK_NOTE } else { "" }
                    );
                    return Ok(finish(SessionOutcome::Failed(reason), usage));
                }
            }
            match read_reply(&job.reply_dir, job.stage.agent, &job.declared_outputs) {
                Ok(envelope) => return Ok(finish(SessionOutcome::Completed(envelope), usage)),
                Err(error) if repairing => {
                    let reason = format!(
                        "reply rejected after one repair: {error}{}",
                        permission_note(awaited.asked_mode, awaited.observed_mode.as_deref())
                    );
                    return Ok(finish(SessionOutcome::Failed(reason), usage));
                }
                Err(error) => {
                    let instruction = repair_instruction(&error, &job.reply_dir);
                    prompt = format!(
                        "{}{REPAIR_HEADING}{instruction}",
                        self.with_resume_note(job)
                    );
                    repair = Some((record.id.clone(), instruction));
                }
            }
        }
        Ok(finish(SessionOutcome::Cancelled, usage))
    }

    /// One attempt. A repair first resumes the failed session with only the instruction, and falls
    /// back to a fresh session with the full `prompt` when that launch or session fails.
    fn run_attempt(
        &self,
        job: &SessionJob,
        prompt: &str,
        resumed: Option<(String, String)>,
        usage: &mut Option<StageUsage>,
    ) -> anyhow::Result<Option<AwaitedSession>> {
        let Some((previous, instruction)) = resumed else {
            return self.run_session(job, prompt, None, usage);
        };
        match self.run_session(job, &instruction, Some(&previous), usage) {
            Ok(Some(awaited)) if awaited.record.status == SessionStatus::Failed => {
                *usage = add_usage(usage.take(), usage_of(&awaited.record));
                warn!(
                    session = previous,
                    "repair resume failed; relaunching fresh"
                );
            }
            Ok(outcome) => return Ok(outcome),
            Err(error) => {
                warn!(session = previous, %error, "repair resume not launched; relaunching fresh");
            }
        }
        self.run_session(job, prompt, None, usage)
    }

    /// Launches and waits, refusing explicit policy changes and falling back only for legacy requests.
    fn run_session(
        &self,
        job: &SessionJob,
        prompt: &str,
        resume_from: Option<&str>,
        usage: &mut Option<StageUsage>,
    ) -> anyhow::Result<Option<AwaitedSession>> {
        let request = self.store.request();
        let requested = requested_stage_mode(request.permission_mode.as_deref(), request.headless)?;
        loop {
            let mode = self.control.permission_mode(requested);
            let unrecorded = usage.as_ref().and_then(|used| used.cost_usd);
            let Some(id) = self.launch(job, prompt, mode, resume_from, unrecorded)? else {
                return Ok(None);
            };
            self.store.attach_session(&job.label, &id)?;
            self.control.track_session(&id);
            let awaited = self.await_session(&id, mode, requested.is_some());
            self.control.untrack_session(&id);
            let Some(awaited) = awaited else {
                return Ok(None);
            };
            if !awaited.refused {
                return Ok(Some(awaited));
            }
            if requested.is_some() {
                anyhow::bail!(
                    "{REFUSED_OVERRIDE}{}",
                    permission_note(mode, awaited.observed_mode.as_deref())
                );
            }
            *usage = add_usage(usage.take(), usage_of(&awaited.record));
            warn!(
                session = id,
                asked = mode.as_wire_str(),
                observed = awaited.observed_mode.as_deref().unwrap_or_default(),
                "claude refused the permission mode of a stage session; falling back"
            );
            self.control.fall_back_permission();
        }
    }

    fn with_resume_note(&self, job: &SessionJob) -> String {
        let resumed = self
            .store
            .row(&job.label)
            .is_some_and(|row| row.resumed && row.attempts > 0);
        if resumed {
            with_resume_note(&job.prompt)
        } else {
            job.prompt.clone()
        }
    }

    fn scope_check(
        &self,
        job: &SessionJob,
        baseline: &crate::models::scope_baseline::ScopeBaseline,
        workspace: &Path,
        outcome: &SessionOutcome,
    ) -> anyhow::Result<ScopeConsequence> {
        let rules = scope::rules_for(&self.store.state(), &job.stage.name)?;
        let verdict = scope_guard::verify(
            baseline,
            &rules,
            workspace,
            self.deps.git.as_ref(),
            self.deps.runner.as_ref(),
        )?;
        Ok(scope_consequence(
            &verdict,
            matches!(outcome, SessionOutcome::Completed(_)),
            scope_guard::allows_repo_writes(&rules),
        ))
    }

    /// Starts the session, waiting for the budget and for a free workspace. `None` when cancelled.
    fn launch(
        &self,
        job: &SessionJob,
        prompt: &str,
        mode: PermissionMode,
        resume_from: Option<&str>,
        unrecorded_cost: Option<f64>,
    ) -> anyhow::Result<Option<String>> {
        let view = self.store.view();
        let provider = self.provider_for(&job.stage, &view)?;
        let mut retry = LAUNCH_RETRY_FIRST;
        loop {
            if self.control.is_cancelled() {
                return Ok(None);
            }
            if !self.deps.budget.allows(&view.template_id) {
                self.control.wait_for_wake(BUDGET_WAIT);
                continue;
            }
            let mut request = self.start_request(job, prompt, &view, &provider, mode, resume_from);
            let spent: f64 = self
                .store
                .view()
                .stages
                .iter()
                .filter_map(|row| row.cost_usd)
                .sum();
            request.max_budget_usd = remaining_budget(
                view.request.max_budget_usd,
                spent + unrecorded_cost.unwrap_or(0.0),
            )?;
            match self.deps.sessions.start(request)? {
                Launch::Started(record) => return Ok(Some(record.id)),
                Launch::Queued(queued) => {
                    if !self.deps.sessions.withdraw_queued(&queued.id)? {
                        return Ok(Some(queued.id));
                    }
                    self.control.wait_for_wake(retry);
                    retry = (retry * 2).min(LAUNCH_RETRY_MAX);
                }
            }
        }
    }

    /// The request of a stage session. One that resumes names no provider: it stays on the one its
    /// parent ran on, which a fallback may have changed.
    fn start_request(
        &self,
        job: &SessionJob,
        prompt: &str,
        view: &NativeRunView,
        provider: &str,
        mode: PermissionMode,
        resume_from: Option<&str>,
    ) -> StartRequest {
        StartRequest {
            project_id: view.request.project_id.clone(),
            engine: Some(Engine::Prompt.as_str().to_string()),
            template_id: Some(view.template_id.clone()),
            target: view.request.target.clone(),
            prompt: Some(prompt.to_string()),
            permission_mode: Some(mode.as_wire_str().to_string()),
            model: view
                .request
                .model
                .clone()
                .or_else(|| Some(job.stage.model.as_str().to_string())),
            effort: view.request.effort.clone(),
            limits: view.request.limits.clone(),
            workflow_mcp: view.request.workflow_mcp.clone(),
            context_from: view
                .request
                .context_from
                .clone()
                .filter(|_| resume_from.is_none()),
            rag_project: aidp_gateway_sessions::rag_mcp::project_of(
                &self.pipe.settings,
                &view.request.project_id,
            ),
            provider: resume_from.is_none().then(|| provider.to_string()),
            route_role: Some(job.stage.agent.as_str().to_string()),
            route_stage: Some(job.stage.name.clone()),
            origin: Some(Origin {
                kind: OriginKind::Run.as_str().to_string(),
                r#ref: Some(view.run_id.clone()),
                label: Some(job.label.clone()),
            }),
            env: session_env(&view.run_id, &job.stage.name, view.autonomous),
            auto_close: Some(true),
            title: Some(format!("{} / {}", view.run_id, job.label)),
            workspace: Some(WorkspaceRequest {
                kind: WorkspaceKind::Path,
                ticket: None,
                name: None,
                path: Some(
                    session_workspace(job.workspace.as_deref(), &view.workspace)
                        .to_string_lossy()
                        .to_string(),
                ),
            }),
            shared_writer_group: Some(view.run_id.clone()),
            add_dirs: stage_add_dirs(
                &view.run_dir,
                self.store.vault_root().as_deref(),
                view.request.headless,
            ),
            headless: view.request.headless,
            resume_from: resume_from.map(str::to_string),
            ..StartRequest::default()
        }
    }

    /// The provider of a stage: the stage's own, the template's per role, the run's, the config default.
    fn provider_for(
        &self,
        stage: &aidp_core::models::stage_spec::StageSpec,
        view: &NativeRunView,
    ) -> anyhow::Result<String> {
        let request = ResolveRequest {
            stage_provider: pipeline::find_stage(&self.pipe, &stage.name)
                .and_then(|found| found.provider.clone()),
            role: stage.agent.as_str().to_string(),
            template_role_providers: self.pipe.settings.providers.clone(),
            launch_override: view
                .request
                .provider_by_role
                .get(stage.agent.as_str())
                .cloned()
                .or_else(|| view.request.provider.clone()),
            tier: Some(stage.model.as_str().to_string()),
            fallback_on_unavailable: false,
        };
        Ok(resolve_provider(&request, &self.deps.sessions.providers_config())?.provider)
    }

    /// The provider handed to an external host: the stage's own, or the matrix's pick for `auto`
    /// and for an autonomous stage whose pinned provider is unavailable or held by the budget.
    fn external_provider(&self, job: &SessionJob, view: &NativeRunView) -> anyhow::Result<String> {
        let provider = self.provider_for(&job.stage, view)?;
        let sessions = &self.deps.sessions;
        let pinned = provider != AUTO_PROVIDER;
        let blocked = || {
            aidp_agents::routing::unavailable_reason(
                &sessions.providers_config(),
                &sessions.launch_signals(true),
                &provider,
            )
            .is_some()
        };
        if pinned && !(view.autonomous && blocked()) {
            return Ok(provider);
        }
        let request = RouteRequest {
            role: job.stage.agent.as_str().to_string(),
            tier: Some(job.stage.model.as_str().to_string()),
            kind: RouteKind::Stage,
            template: Some(view.template_id.clone()),
            stage: Some(job.stage.name.clone()),
            prompt_chars: job.prompt.chars().count(),
            text: job.prompt.clone(),
        };
        let pinned = pinned.then_some(provider.as_str());
        Ok(sessions
            .route(&request, Some(&view.run_id), view.autonomous, pinned)
            .chosen)
    }

    /// Waits for the session to leave `running`. A cancelled run stops the session once, and so does a
    /// permission mode claude refused.
    fn await_session(
        &self,
        id: &str,
        asked: PermissionMode,
        explicit: bool,
    ) -> Option<AwaitedSession> {
        let mut stopped = false;
        let mut refused = false;
        let mut observed: Option<String> = None;
        loop {
            let record = self.deps.sessions.get(id)?;
            if observed.is_none() {
                observed.clone_from(&record.effective_permission_mode);
                refused = if explicit {
                    explicit_permission_refused(asked, observed.as_deref())
                } else {
                    permission_refused(asked, observed.as_deref())
                };
            }
            if record.status.is_final() {
                return Some(AwaitedSession {
                    record,
                    asked_mode: asked,
                    observed_mode: observed,
                    refused,
                });
            }
            if (self.control.is_cancelled() || refused) && !stopped {
                stopped = true;
                if let Err(error) = self.deps.sessions.cancel(id) {
                    warn!(session = id, %error, "cancel of a stage session failed");
                }
            }
            std::thread::sleep(self.deps.poll_interval);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/dispatch_tests.rs"]
mod tests;
