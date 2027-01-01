use super::CommandOutput;
use crate::args::common::DaemonUrl;
use crate::args::flow::Op;
use crate::ctx::Ctx;
use crate::models::constants::flow_git::*;
use crate::models::constants::flow_pr::*;
use crate::models::enums::{BranchKind, ValidationStatus};
use crate::models::ticket_context::TicketContext;
use crate::models::ticket_heading::TicketHeading;
use crate::models::validation_report_body::ValidationReportBody;
use aidp_core::models::constants::git::{self, LOCAL_REF_PREFIX, ORIGIN_REMOTE};
use aidp_core::tool_client::ToolClient;
use aidp_core::{ExitStatus, Format, TypedExit};
use aidp_flows::{validate, Catalog, FlowDef, Report};
use aidp_gateway::flows::events::{FIELD_CURRENT, FIELD_KEY, FIELD_STATUS};
use aidp_gateway::flows::http_routes::FlowVerb;
use aidp_gateway::flows::registry::{BuiltinAction, BuiltinProbe};
use aidp_gateway::models::enums::api_status::ApiStatus;
use aidp_gateway::models::gateway_http_error::GatewayHttpError;
use aidp_gateway::models::gateway_unreachable::GatewayUnreachable;
use aidp_integrations::models::flow_branch_report::FlowBranchReport;
use aidp_integrations::models::flow_pr_file::FlowPrFile;
use aidp_integrations::models::flow_pr_report::FlowPrReport;
use aidp_integrations::models::resolved_pr::ResolvedPr;
use aidp_integrations::pr::PrState;
use aidp_integrations::{branch_publish, gh};
use aidp_memory::models::constants::knowledge_proposals::{WIKILINK_CLOSE, WIKILINK_OPEN};
use aidp_tickets::model::{IssueType, Ticket};
use aidp_tickets::store::TicketStore;
use aidp_util::names::PR_FILE;
use aidp_util::text::split_frontmatter;
use serde::de::value::{Error as ValueError, StrDeserializer};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use std::str::FromStr;

mod bug;
mod checkout;
mod unity_focus;
mod unity_ready;
mod unity_refresh;
mod unity_restore;
mod unity_sync;

const SETTING_SEPARATOR: char = '=';
const NO_VALUE_LABEL: &str = "-";
const GIT_FAILED_MESSAGE: &str = "git failed";

/// Dispatches `aidp flow`: `validate` and `show` read a file, every other verb calls the daemon.
pub fn run(ctx: &Ctx, op: Op) -> anyhow::Result<CommandOutput> {
    match op {
        Op::Validate { path } => validate_file(ctx, &path),
        Op::Show { path } => show_file(ctx, &path),
        Op::GitBranch { key } => git_branch(ctx, &key),
        Op::GitCheckout { key } => checkout::git_checkout(ctx, &key),
        Op::GitRestore { key } => checkout::git_restore(ctx, &key),
        Op::UnityRefresh {
            timeout,
            wait_multiplier,
        } => unity_refresh::unity_refresh(&ctx.workspace(), timeout, wait_multiplier),
        Op::UnityReady { key, timeout } => unity_ready::unity_ready(ctx, &key, timeout),
        Op::UnitySync {
            key,
            target_ref,
            base,
            refresh_timeout,
        } => unity_sync::unity_sync(ctx, &key, target_ref, base, refresh_timeout),
        Op::UnityRestore {
            key: _,
            base,
            refresh_timeout,
        } => unity_restore::unity_restore(ctx, base, refresh_timeout),
        Op::UnityFocus => unity_focus::unity_focus(&ctx.workspace()),
        Op::GitPush { branch } => git_push(ctx, branch.as_deref()),
        Op::BugCreate {
            key,
            report_file,
            body_file,
            summary,
            allow_extra,
        } => bug::bug_create(
            ctx,
            &key,
            report_file.as_deref(),
            body_file.as_deref(),
            summary.as_deref().unwrap_or_default(),
            allow_extra,
        ),
        Op::BugRearm { key } => bug::bug_rearm(ctx, &key),
        Op::PrCreate {
            key,
            branch,
            body_file,
            draft,
        } => pr_create(ctx, &key, branch.as_deref(), &body_file, draft),
        Op::List {
            url: DaemonUrl { url },
        } => daemon(ctx, aidp_gateway::client::list_flows(&url)),
        Op::Start {
            ticket,
            flow,
            settings,
            url: DaemonUrl { url },
        } => {
            let settings = parse_settings(&settings)?;
            daemon(
                ctx,
                aidp_gateway::client::start_flow(&url, &ticket, flow.as_deref(), settings),
            )
        }
        Op::Status {
            key,
            url: DaemonUrl { url },
        } => daemon(ctx, aidp_gateway::client::get_flow(&url, &key)),
        Op::Approve {
            key,
            step,
            reject,
            url: DaemonUrl { url },
        } => {
            let verb = if reject {
                FlowVerb::Reject
            } else {
                FlowVerb::Approve
            };
            step_verb(ctx, &url, &key, &step, verb)
        }
        Op::Verdict {
            key,
            step,
            ok,
            report,
            url: DaemonUrl { url },
        } => daemon(
            ctx,
            aidp_gateway::client::verdict(&url, &key, &step, ok, report.as_deref()),
        ),
        Op::Retry {
            key,
            step,
            url: DaemonUrl { url },
        } => step_verb(ctx, &url, &key, &step, FlowVerb::Retry),
        Op::Skip {
            key,
            step,
            url: DaemonUrl { url },
        } => step_verb(ctx, &url, &key, &step, FlowVerb::Skip),
        Op::Pause {
            key,
            url: DaemonUrl { url },
        } => flow_verb(ctx, &url, &key, FlowVerb::Pause),
        Op::Resume {
            key,
            url: DaemonUrl { url },
        } => flow_verb(ctx, &url, &key, FlowVerb::Resume),
        Op::Abort {
            key,
            url: DaemonUrl { url },
        } => flow_verb(ctx, &url, &key, FlowVerb::Abort),
    }
}

fn fmt(ctx: &Ctx) -> Format {
    ctx.format().unwrap_or(Format::JsonCompact)
}

fn flow_verb(
    ctx: &Ctx,
    url: &Option<String>,
    key: &str,
    verb: FlowVerb,
) -> anyhow::Result<CommandOutput> {
    daemon(ctx, aidp_gateway::client::flow_action(url, key, verb))
}

fn step_verb(
    ctx: &Ctx,
    url: &Option<String>,
    key: &str,
    step: &str,
    verb: FlowVerb,
) -> anyhow::Result<CommandOutput> {
    daemon(ctx, aidp_gateway::client::step_action(url, key, step, verb))
}

/// Renders a daemon answer, or turns a daemon failure into the documented exit status.
fn daemon(ctx: &Ctx, answer: anyhow::Result<Value>) -> anyhow::Result<CommandOutput> {
    match answer {
        Ok(value) => render(fmt(ctx), &value),
        Err(error) => Err(daemon_failure(error)),
    }
}

/// Maps a daemon failure to its exit status; the message is kept as is.
pub(super) fn daemon_failure(error: anyhow::Error) -> anyhow::Error {
    let message = format!("{error}");
    let status = match error.downcast_ref::<GatewayHttpError>() {
        Some(refusal) => match ApiStatus::from_status(refusal.status) {
            ApiStatus::Unauthorized | ApiStatus::Forbidden | ApiStatus::Conflict => {
                ExitStatus::PolicyRefusal
            }
            ApiStatus::NotFound => ExitStatus::NotFound,
            ApiStatus::BadRequest => ExitStatus::Usage,
            _ => ExitStatus::Internal,
        },
        None if error.is::<GatewayUnreachable>() => ExitStatus::UpstreamFailure,
        None => ExitStatus::Internal,
    };
    TypedExit { status, message }.into()
}

fn render(format: Format, value: &Value) -> anyhow::Result<CommandOutput> {
    let rendered = match format {
        Format::Text => text_view(value),
        other => crate::output::render_value(other, value)?,
    };
    Ok(CommandOutput::text(rendered))
}

/// One line per run for a list, a key/status line for one run, pretty JSON otherwise.
fn text_view(value: &Value) -> String {
    match value {
        Value::Array(runs) => runs.iter().map(run_line).collect::<Vec<_>>().join("\n"),
        Value::Object(map) if map.contains_key(FIELD_KEY) && map.contains_key(FIELD_STATUS) => {
            run_line(value)
        }
        other => serde_json::to_string_pretty(other).unwrap_or_default(),
    }
}

fn run_line(run: &Value) -> String {
    format!(
        "{}  {}  {}",
        label(&run[FIELD_KEY]),
        label(&run[FIELD_STATUS]),
        label(&run[FIELD_CURRENT])
    )
}

fn label(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| NO_VALUE_LABEL.to_string(), str::to_string)
}

/// Turns repeated `key=value` flags into a JSON object. A value that parses as JSON keeps its type.
fn parse_settings(pairs: &[String]) -> anyhow::Result<Option<Value>> {
    if pairs.is_empty() {
        return Ok(None);
    }
    let mut map = serde_json::Map::new();
    for pair in pairs {
        let Some((key, raw)) = pair.split_once(SETTING_SEPARATOR) else {
            return Err(TypedExit {
                status: ExitStatus::Usage,
                message: format!("--setting expects key=value, got `{pair}`"),
            }
            .into());
        };
        let value = serde_json::from_str(raw).unwrap_or_else(|_| json!(raw));
        map.insert(key.to_string(), value);
    }
    Ok(Some(Value::Object(map)))
}

/// Reads and parses a definition file; a missing file is `NotFound`, a bad one a negative verdict.
fn load_definition(path: &Path) -> anyhow::Result<FlowDef> {
    let text = std::fs::read_to_string(path).map_err(|error| TypedExit {
        status: if error.kind() == std::io::ErrorKind::NotFound {
            ExitStatus::NotFound
        } else {
            ExitStatus::Internal
        },
        message: format!("flow file {}: {error}", path.display()),
    })?;
    FlowDef::from_yaml(&text).map_err(|error| {
        TypedExit {
            status: ExitStatus::NegativeVerdict,
            message: format!("{}: {error}", path.display()),
        }
        .into()
    })
}

fn show_file(ctx: &Ctx, path: &Path) -> anyhow::Result<CommandOutput> {
    let def = load_definition(path)?;
    let value = serde_json::to_value(&def)?;
    let rendered = match fmt(ctx) {
        Format::Text => serde_json::to_string_pretty(&value)?,
        other => crate::output::render_value(other, &value)?,
    };
    Ok(CommandOutput::text(rendered))
}

/// The registry ids and, when readable, the pipeline templates a definition may reference.
fn build_catalog(ctx: &Ctx) -> Catalog {
    let pipelines = crate::pipelines::discover_pipelines(ctx, &ctx.workspace())
        .ok()
        .map(|found| found.into_iter().map(|(id, _)| id).collect::<BTreeSet<_>>());
    builtin_catalog(pipelines)
}

/// A catalog holding every builtin action and wait probe of the gateway registry.
pub(crate) fn builtin_catalog(pipelines: Option<BTreeSet<String>>) -> Catalog {
    Catalog {
        actions: BuiltinAction::ALL
            .iter()
            .map(|action| action.as_str().to_string())
            .collect(),
        wait_probes: BuiltinProbe::ALL
            .iter()
            .map(|probe| probe.as_str().to_string())
            .collect(),
        pipelines,
    }
}

fn validate_file(ctx: &Ctx, path: &Path) -> anyhow::Result<CommandOutput> {
    let def = load_definition(path)?;
    let report = validate(&def, &build_catalog(ctx));
    let valid = report.is_valid();
    let rendered = render_report(fmt(ctx), path, &def, &report)?;
    let output = CommandOutput::text(rendered);
    Ok(if valid {
        output
    } else {
        output.with_exit(ExitStatus::NegativeVerdict)
    })
}

fn render_report(
    format: Format,
    path: &Path,
    def: &FlowDef,
    report: &Report,
) -> anyhow::Result<String> {
    if format == Format::Text {
        return Ok(text_report(path, report));
    }
    let body = ValidationReportBody {
        ok: report.is_valid(),
        id: &def.id,
        path,
        errors: &report.errors,
        warnings: &report.warnings,
    };
    let value = serde_json::to_value(&body)?;
    crate::output::render_value(format, &value)
}

fn text_report(path: &Path, report: &Report) -> String {
    let mut lines = vec![format!(
        "{}: {}",
        path.display(),
        ValidationStatus::of(report.is_valid()).as_str()
    )];
    lines.extend(
        report
            .errors
            .iter()
            .map(|issue| format!("error: {}", issue.message)),
    );
    lines.extend(
        report
            .warnings
            .iter()
            .map(|issue| format!("warning: {}", issue.message)),
    );
    lines.join("\n")
}

fn typed(status: ExitStatus, message: impl Into<String>) -> anyhow::Error {
    TypedExit {
        status,
        message: message.into(),
    }
    .into()
}

fn report_output(report: &impl serde::Serialize) -> anyhow::Result<CommandOutput> {
    Ok(CommandOutput::json(
        Some(Format::JsonCompact),
        serde_json::to_value(report)?,
    ))
}

#[cfg(test)]
/// The branch prefix of an issue type name; an unparsable name counts as a story.
pub(crate) fn branch_prefix(issue_type: &str) -> &'static str {
    BranchKind::from(parse_issue_type(issue_type)).prefix()
}

/// The issue type named `raw`, `Story` when it is not one of the known types.
fn parse_issue_type(raw: &str) -> IssueType {
    IssueType::from_str(raw).unwrap_or(IssueType::Story)
}

#[cfg(test)]
/// The working branch of ticket `key` whose issue type is named `issue_type`.
pub(crate) fn branch_name(key: &str, issue_type: &str) -> String {
    branch_of(key, parse_issue_type(issue_type))
}

fn branch_of(key: &str, issue_type: IssueType) -> String {
    format!("{}{key}", BranchKind::from(issue_type).prefix())
}

/// The author emails of `lines` (`%ae<TAB>%cn<TAB>%ce`, one commit per line) that are not
/// `own_email`, without duplicates. A commit committed by GitHub itself (host-published) is not foreign.
pub(crate) fn foreign_authors(lines: &str, own_email: &str) -> Vec<String> {
    let mut foreign: Vec<String> = lines
        .lines()
        .filter_map(|line| {
            let mut fields = line.split(LOG_FIELD_SEPARATOR).map(str::trim);
            let author = fields.next().filter(|author| !author.is_empty())?;
            let by_github = fields
                .next()
                .is_some_and(|name| name == GITHUB_COMMITTER_NAME)
                && fields
                    .next()
                    .is_some_and(|email| email.eq_ignore_ascii_case(GITHUB_COMMITTER_EMAIL));
            let own = author.eq_ignore_ascii_case(own_email.trim());
            (!own && !by_github).then(|| author.to_string())
        })
        .collect();
    foreign.sort();
    foreign.dedup();
    foreign
}

/// The ticket `key` of the vault (local or a GitHub mirror); `None` for an unknown key.
fn local_ticket(ctx: &Ctx, key: &str) -> Option<Ticket> {
    let vault = aidp_core::vault::resolve(ctx.vault_flag(), &ctx.workspace())?;
    let store = match TicketStore::open(&vault.root) {
        Ok(store) => store,
        Err(error) => {
            tracing::warn!(%error, vault = %vault.root.display(), "ticket store not opened");
            return None;
        }
    };
    let (ticket, _, _) = store.get(key).ok()?;
    Some(ticket)
}

fn flow_ticket(ctx: &Ctx, key: &str) -> Option<Value> {
    let vault = aidp_core::vault::resolve(ctx.vault_flag(), &ctx.workspace())?;
    let state_dir = aidp_gateway::paths::state_dir().ok()?;
    if !aidp_state::db_path(&state_dir).is_file() {
        return None;
    }
    let store = aidp_gateway::flows::store::FlowStore::new(vault.root, state_dir);
    let entry = store.index_get(key)?;
    store.load_state(&entry.repo, key).map(|state| state.ticket)
}

fn ticket_context(ctx: &Ctx, key: &str) -> TicketContext {
    TicketContext {
        key: key.to_string(),
        local: local_ticket(ctx, key),
        snapshot: flow_ticket(ctx, key).unwrap_or(Value::Null),
    }
}

/// The trimmed, non-empty string `field` of the flow's ticket snapshot.
fn snapshot_text<'a>(ticket: &'a TicketContext, field: &str) -> Option<&'a str> {
    ticket
        .snapshot
        .get(field)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// The branch of the ticket: `fix/` for a bug, `feat/` otherwise, followed by the ticket key. The
/// issue type is the local ticket's, else the snapshot's, else a task.
fn context_branch(ticket: &TicketContext) -> String {
    let field = aidp_gateway::models::constants::flow_execution::TICKET_KEY;
    let key = ticket
        .snapshot
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or(&ticket.key);
    let kind = ticket.local.as_ref().map(|local| local.r#type).or_else(|| {
        ticket
            .snapshot
            .get(aidp_gateway::models::constants::flow_execution::TICKET_TYPE)
            .and_then(Value::as_str)
            .map(parse_issue_type)
    });
    branch_of(key, kind.unwrap_or(IssueType::Task))
}

fn git_output(ctx: &Ctx, workspace: &Path, args: &[&str]) -> anyhow::Result<std::process::Output> {
    Ok(ToolClient::git(ctx.runner.as_ref(), workspace).output(args)?)
}

fn git_succeeds(ctx: &Ctx, workspace: &Path, args: &[&str]) -> anyhow::Result<bool> {
    Ok(git_output(ctx, workspace, args)?.status.success())
}

fn git_stdout(ctx: &Ctx, workspace: &Path, args: &[&str]) -> anyhow::Result<String> {
    let output = git_output(ctx, workspace, args)?;
    if !output.status.success() {
        return Err(typed(
            ExitStatus::UpstreamFailure,
            format!(
                "{GIT_FAILED_MESSAGE}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// The arguments of a quiet `git rev-parse --verify` of `reference`.
fn verify_args(reference: &str) -> Vec<&str> {
    VERIFY_ARGS.iter().copied().chain([reference]).collect()
}

pub(super) fn git_branch(ctx: &Ctx, key: &str) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    let ticket = ticket_context(ctx, key);
    let branch = context_branch(&ticket);
    let local_ref = format!("{LOCAL_REF_PREFIX}{branch}");
    if git_succeeds(ctx, &workspace, &verify_args(&local_ref))? {
        return report_output(&FlowBranchReport {
            branch,
            created: false,
        });
    }
    let listed = git_stdout(
        ctx,
        &workspace,
        &[git::LS_REMOTE, GIT_HEADS_FLAG, ORIGIN_REMOTE, &branch],
    )?;
    let ticket_base = own_base(ticket.local.as_ref());
    if listed.trim().is_empty() {
        refresh_start_refs(ctx, &workspace, ticket_base.as_deref())?;
        match ticket_base.as_deref() {
            // A bug ticket leaves its parent's branch, never the default one.
            Some(own) => {
                let start = format!("{ORIGIN_REMOTE}/{own}");
                git_stdout(
                    ctx,
                    &workspace,
                    &[git::SWITCH, GIT_CREATE_FLAG, &branch, &start],
                )?;
            }
            None => {
                git_stdout(ctx, &workspace, &[git::SWITCH, GIT_CREATE_FLAG, &branch])?;
            }
        }
        return report_output(&FlowBranchReport {
            branch,
            created: true,
        });
    }
    git_stdout(ctx, &workspace, &[git::FETCH, ORIGIN_REMOTE, &branch])?;
    let base_ref = match ticket_base {
        Some(own) => format!("{ORIGIN_REMOTE}/{own}"),
        None if git_succeeds(ctx, &workspace, &verify_args(git::ORIGIN_HEAD_REF))? => {
            git::ORIGIN_HEAD_REF.to_string()
        }
        None if git_succeeds(ctx, &workspace, &verify_args(ORIGIN_DEFAULT_REF))? => {
            ORIGIN_DEFAULT_REF.to_string()
        }
        None => format!(
            "{ORIGIN_REMOTE}/{}",
            checkout::base_branch(ctx, &workspace)?
        ),
    };
    let remote_ref = format!("{ORIGIN_REMOTE}/{branch}");
    checkout::refuse_foreign_commits(ctx, &workspace, &remote_ref, &base_ref)?;
    git_stdout(ctx, &workspace, &[git::SWITCH, &branch])?;
    report_output(&FlowBranchReport {
        branch,
        created: false,
    })
}

/// Refreshes the refs a new branch starts from: the ticket's own base (an error when it cannot be
/// fetched and is not known locally either) and the default branch (best effort).
fn refresh_start_refs(ctx: &Ctx, workspace: &Path, own_base: Option<&str>) -> anyhow::Result<()> {
    if let Ok(default) = checkout::base_branch(ctx, workspace) {
        let _ = git_output(ctx, workspace, &[git::FETCH, ORIGIN_REMOTE, &default]);
    }
    let Some(own) = own_base else {
        return Ok(());
    };
    let fetched = git_output(ctx, workspace, &[git::FETCH, ORIGIN_REMOTE, own])?;
    let remote_ref = format!("{ORIGIN_REMOTE}/{own}");
    if fetched.status.success() || git_succeeds(ctx, workspace, &verify_args(&remote_ref))? {
        return Ok(());
    }
    Err(typed(
        ExitStatus::UpstreamFailure,
        format!(
            "{GIT_FAILED_MESSAGE}: base branch {remote_ref} cannot be fetched: {}",
            String::from_utf8_lossy(&fetched.stderr).trim()
        ),
    ))
}

/// The branch ticket `key` starts from and its pull request targets, when it is not the default one
/// (a bug ticket: its parent's branch).
pub(crate) fn base_branch_of(ctx: &Ctx, key: &str) -> Option<String> {
    own_base(local_ticket(ctx, key).as_ref())
}

/// [`base_branch_of`] on a ticket already read.
fn own_base(local: Option<&Ticket>) -> Option<String> {
    local?
        .github
        .as_ref()
        .and_then(|github| github.base_branch.clone())
        .filter(|base| !base.trim().is_empty())
}

/// Publishes the worktree's branch through the GitHub API and prints `{branch, sha, changed}`.
/// A new branch of a bug ticket starts where it leaves its parent's branch.
fn git_push(ctx: &Ctx, branch: Option<&str>) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    let current = gh::in_dir(&workspace, gh::current_branch);
    let base = branch
        .map(str::to_string)
        .or(current)
        .and_then(|name| aidp_integrations::branch_key::ticket_key_from_branch(&name))
        .and_then(|key| base_branch_of(ctx, &key));
    report_output(&branch_publish::publish_in(
        ctx.runner.as_ref(),
        &workspace,
        branch,
        base.as_deref(),
    )?)
}

/// Opens the draft pull request of the ticket branch unless one is open, then writes its `pr.json`
/// next to the body file, where the flow reads the pull request from.
fn pr_create(
    ctx: &Ctx,
    key: &str,
    branch: Option<&str>,
    body_file: &Path,
    draft: bool,
) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    gh::in_dir(&workspace, || {
        let branch = branch
            .map(str::to_string)
            .or_else(gh::current_branch)
            .ok_or_else(|| typed(ExitStatus::NotFound, NO_BRANCH_MESSAGE))?;
        let open = open_pr_of(&branch)?;
        let changed = open.is_none();
        let pull = match open {
            Some(pull) => pull,
            None => {
                let text = github_body(&read_pr_body(body_file)?);
                let ticket = ticket_context(ctx, key);
                let body = closing_body(ticket.local.as_ref(), text);
                let title = pr_title(&ticket_heading(&ticket));
                let base = own_base(ticket.local.as_ref());
                gh::pr_create_for_head(&title, &body, &branch, base.as_deref(), draft)
                    .map_err(|error| typed(ExitStatus::UpstreamFailure, error.to_string()))?;
                open_pr_of(&branch)?
                    .ok_or_else(|| typed(ExitStatus::UpstreamFailure, NO_OPENED_PR_MESSAGE))?
            }
        };
        let file = pr_file(pull, &branch)?;
        let pr_path = body_file.with_file_name(PR_FILE);
        std::fs::write(&pr_path, serde_json::to_string_pretty(&file)?)?;
        report_output(&FlowPrReport {
            pr: pr_path.display().to_string(),
            number: file.pr_number,
            url: file.pr_url,
            branch,
            changed,
        })
    })
}

/// The `pr.json` of `pull`; a reply without its URL or repository is an upstream failure.
fn pr_file(pull: ResolvedPr, branch: &str) -> anyhow::Result<FlowPrFile> {
    let filled = |value: Option<String>| value.filter(|text| !text.is_empty());
    let (Some(pr_url), Some(repository)) = (filled(pull.url), filled(pull.repo)) else {
        return Err(typed(
            ExitStatus::UpstreamFailure,
            format!(
                "GitHub gave no URL or repository for pull request #{}",
                pull.number
            ),
        ));
    };
    Ok(FlowPrFile {
        pr_number: pull.number,
        pr_url,
        repository,
        branch: branch.to_string(),
        commit_sha: pull.head_sha,
    })
}

/// `body` ending with `Closes #<n>` when the ticket mirrors GitHub issue `<n>`: merging the pull
/// request then closes the issue.
fn closing_body(local: Option<&Ticket>, body: String) -> String {
    match local.and_then(|ticket| ticket.github.as_ref()) {
        Some(meta) => aidp_tickets::github_sync::with_closing_line(&body, meta.number),
        None => body,
    }
}

/// The pull request body; creating a pull request needs it, reusing one does not.
fn read_pr_body(body_file: &Path) -> anyhow::Result<String> {
    std::fs::read_to_string(body_file).map_err(|error| {
        typed(
            ExitStatus::Usage,
            format!(
                "body file {} is required to create the pull request: {error}",
                body_file.display()
            ),
        )
    })
}

/// The body as GitHub shows it: no leading YAML front matter, wikilinks turned into plain text.
pub(crate) fn github_body(markdown: &str) -> String {
    let body = split_frontmatter(markdown).map_or(markdown, |(_, body)| body);
    unlink_wikilinks(body)
}

/// `[[target|label]]` becomes `label`; `[[target]]` becomes the last segment of `target`, extension dropped.
fn unlink_wikilinks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(WIKILINK_OPEN) {
        let inner = &rest[start + WIKILINK_OPEN.len()..];
        let closing = inner
            .find(WIKILINK_CLOSE)
            .filter(|end| !inner[..*end].contains('\n'));
        let Some(end) = closing else {
            // An unclosed `[[` stays as text; later links are still converted.
            out.push_str(&rest[..start + WIKILINK_OPEN.len()]);
            rest = inner;
            continue;
        };
        out.push_str(&rest[..start]);
        let link = &inner[..end];
        match link.split_once(WIKILINK_ALIAS_SEPARATOR) {
            Some((_, label)) => out.push_str(label),
            None => {
                let name = link.rsplit('/').next().unwrap_or(link);
                out.push_str(name.rsplit_once('.').map_or(name, |(stem, _)| stem));
            }
        }
        rest = &inner[end + WIKILINK_CLOSE.len()..];
    }
    out.push_str(rest);
    out
}

/// The open pull request whose head is `branch`; a closed or merged one does not count.
fn open_pr_of(branch: &str) -> anyhow::Result<Option<ResolvedPr>> {
    let pull = gh::pr_resolve_checked(Some(branch), None)
        .map_err(|error| typed(ExitStatus::UpstreamFailure, error.to_string()))?;
    Ok(pull.filter(|pull| {
        pull.state.as_deref().is_some_and(|state| {
            PrState::deserialize(StrDeserializer::<ValueError>::new(state))
                .is_ok_and(|state| state == PrState::Open)
        })
    }))
}

/// `<type>(<KEY>): <summary>`, the type being `fix` for a bug and `feat` otherwise.
pub(crate) fn pr_title(heading: &TicketHeading) -> String {
    format!(
        "{}({}): {}",
        BranchKind::from(heading.issue_type).commit_type(),
        heading.key,
        heading.summary
    )
}

/// The type, business key and summary of the ticket: its local note, else the flow's ticket snapshot.
fn ticket_heading(ticket: &TicketContext) -> TicketHeading {
    if let Some(local) = &ticket.local {
        return TicketHeading {
            issue_type: local.r#type,
            key: local.key.clone(),
            summary: local.summary.clone(),
        };
    }
    let key = snapshot_text(
        ticket,
        aidp_gateway::models::constants::flow_execution::TICKET_KEY,
    )
    .unwrap_or(&ticket.key);
    let issue_type = snapshot_text(
        ticket,
        aidp_gateway::models::constants::flow_execution::TICKET_TYPE,
    );
    let summary = snapshot_text(
        ticket,
        aidp_gateway::models::constants::flow_inputs::TICKET_SUMMARY,
    );
    TicketHeading {
        issue_type: parse_issue_type(issue_type.unwrap_or_default()),
        key: key.to_string(),
        summary: summary.unwrap_or(key).to_string(),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/flow_daemon_tests.rs"]
mod flow_daemon_tests;

#[cfg(test)]
#[path = "../../tests/unit/flow_composite_tests.rs"]
mod flow_composite_tests;

#[cfg(test)]
#[path = "../../tests/unit/flow_catalog_tests.rs"]
mod flow_catalog_tests;

#[cfg(test)]
#[path = "../../tests/unit/flow_pr_body_tests.rs"]
mod flow_pr_body_tests;
