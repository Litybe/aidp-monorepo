//! The launch side of the session manager: `start`, provider resolution, admission and spawn.

use super::*;
use crate::models::constants::session_project as project_const;
use crate::models::enums::session_error::SessionError;
use crate::models::launch_candidate::LaunchCandidate;
use crate::models::launch_context::LaunchContext;
use crate::models::record_facts::RecordFacts;
use aidp_agents::RoutingDecision;
use aidp_gateway_base::models::constants::http_api::PROJECT_NOT_FOUND;
use aidp_gateway_base::models::constants::session_elements::IMAGES_ONLY_PROMPT;
use aidp_gateway_base::models::enums::origin_kind::OriginKind;
use aidp_gateway_base::models::enums::queue_reason::QueueReason;
use aidp_gateway_base::models::launch::Launch;
use aidp_gateway_base::models::origin::Origin;
use aidp_gateway_base::models::start_request::StartRequest;
use aidp_util::carried_error::CarriedError;
use aidp_util::env::ALLOWED_PUSH_BRANCH_ENV;
use aidp_util::paths::{path_key, path_under};

impl SessionManager {
    /// Starts `req`, or queues it as a `queued` session; with a claimed `existing` entry it launches
    /// that entry's session instead and returns `Launch::Queued` when the ceilings still refuse it.
    #[tracing::instrument(
        target = SESSIONS_LOG_TARGET,
        skip_all,
        fields(run_id = tracing::field::Empty, ticket_key = tracing::field::Empty, session_id = tracing::field::Empty)
    )]
    pub(super) fn launch(
        self: &Arc<Self>,
        id: String,
        mut req: StartRequest,
        existing: Option<QueuedLaunch>,
    ) -> anyhow::Result<Launch> {
        self.refuse_reserved_env(&req.env)?;
        limits_spec(&req).validate_policy()?;
        let (context, screening_spec) = self.prepare_launch(&mut req, existing.as_ref())?;
        let (chosen, resume_session_id) = self.choose_provider(&req, &context, &screening_spec)?;
        let LaunchProvider {
            provider,
            model,
            decision,
        } = chosen;

        let span = tracing::Span::current();
        span.record(FIELD_SESSION_ID, id.as_str());
        if let Some(ticket_key) = req.origin.as_ref().and_then(|o| o.r#ref.as_deref()) {
            span.record(FIELD_TICKET_KEY, ticket_key);
        }

        let chain = self.chain_to_parent(&id, &req)?;
        let prompt = self.launch_prompt(&req, &context, &chain.block);
        let origin = req
            .origin
            .clone()
            .unwrap_or_else(|| Origin::new(OriginKind::Api.as_str()));

        let (extra_env, mut agent_spec) = self.complete_spec(&req, &provider, screening_spec)?;
        agent_spec.model = model;
        agent_spec.resume_session_id = resume_session_id;
        agent_spec.max_budget_usd = chain.max_budget_usd;
        provider.validate_spec(&agent_spec)?;
        let unenforced = provider.unenforced_restrictions(&agent_spec);

        let ResolvedWorkspace {
            workspace,
            mut warnings,
        } = self.launch_workspace(&req, &context, &origin)?;
        agent_spec.work_dir.clone_from(&workspace.path);
        self.open_mcp_hub(&id, &req, &workspace.path, &extra_env, &mut agent_spec)?;
        if context.resuming.is_some() && !workspace.path.is_dir() {
            bail!(crate::models::constants::session_resume::RESUME_WORKSPACE_GONE);
        }
        let workspace_key = workspace.key();
        for rule in unenforced {
            if !warnings.contains(&rule) {
                warnings.push(rule);
            }
        }
        let mut record = new_record(
            &req,
            RecordFacts {
                id: &id,
                project: &context.project,
                engine: &context.engine,
                provider: &provider,
                agent_spec: &agent_spec,
                chain_depth: chain.depth,
                prompt: &prompt,
                origin: &origin,
                workspace: &workspace,
                warnings,
            },
        );
        record.use_plain_paths();

        let candidate = LaunchCandidate {
            record,
            workspace_key,
            agent_spec,
            provider,
            decision,
        };
        let (rec, live, events) = match self.admit(&req, &context, existing, candidate)? {
            Admitted::Queued(entry) => return Ok(Launch::Queued(entry)),
            Admitted::Running(rec, live, events) => (rec, live, events),
        };

        self.bus.emit(EVENT_STARTED, Self::summary(&rec));

        self.send_opening(&req, &context, &id, &live, &workspace.path, &prompt);
        self.spawn_pump(id, live, events);
        Ok(Launch::Started(rec))
    }

    /// Completes `req` from the session it resumes or continues, checks it, and returns the spec
    /// the providers are screened against.
    fn prepare_launch(
        &self,
        req: &mut StartRequest,
        existing: Option<&QueuedLaunch>,
    ) -> anyhow::Result<(LaunchContext, AgentSpec)> {
        let resuming = existing
            .and_then(|entry| self.snapshot(&entry.id))
            .filter(|record| record.resumed);
        if let Some(record) = &resuming {
            replay_stored_launch(req, record);
        }
        self.inherit_from_parent(req)?;
        let mcp_configuration = self
            .mcp_configurations
            .resolve(req.limits.mcp_config_id.as_deref())?;
        let project = launch_project(&self.projects, req)?;
        let (engine, images) = checked_launch(req)?;
        let route_request = route_request(req);
        let permission_mode = launch_permission_mode(req.permission_mode.as_deref(), req.headless)?;
        let profile = SessionProfile::from_env(&req.env);
        let allowed_push_branch = req
            .env
            .get(ALLOWED_PUSH_BRANCH_ENV)
            .filter(|_| profile == SessionProfile::Autonomous)
            .cloned();
        let screening_spec = AgentSpec {
            permission_mode,
            mcp_configuration,
            strict_mcp_config: req.limits.strict_mcp_config,
            max_budget_usd: req.max_budget_usd,
            allowed_tools: req.allowed_tools.clone(),
            autonomous: profile == SessionProfile::Autonomous,
            allowed_push_branch,
            ..limits_spec(req)
        };
        let context = LaunchContext {
            resuming,
            project,
            engine,
            images,
            route_request,
        };
        Ok((context, screening_spec))
    }

    /// The provider of the launch, able to take its images, and the provider session it resumes.
    fn choose_provider(
        &self,
        req: &StartRequest,
        context: &LaunchContext,
        screening_spec: &AgentSpec,
    ) -> anyhow::Result<(LaunchProvider, Option<String>)> {
        let chosen = self.resolve_launch_provider(
            req.model.as_deref().filter(|m| !m.is_empty()),
            req.provider.as_deref().filter(|p| !p.is_empty()),
            &context.route_request,
            Some(screening_spec),
            context.resuming.is_some() || req.resume_from.is_some(),
        )?;
        if !context.images.is_empty() && !chosen.provider.capabilities().images {
            bail!(aidp_gateway_base::models::constants::launch_policy::IMAGES_UNSUPPORTED);
        }
        let resume_session_id = match &context.resuming {
            Some(record) => Some(crate::session_resume::resumable_session_id(
                record,
                &chosen.provider,
            )?),
            None => self.resume_session_id(&chosen.provider, req, &context.project)?,
        };
        Ok((chosen, resume_session_id))
    }

    /// The first prompt of the launch, followed by the documents of the run it continues.
    fn launch_prompt(
        &self,
        req: &StartRequest,
        context: &LaunchContext,
        chain_block: &str,
    ) -> String {
        let root = self.configured_skill_root().unwrap_or_default();
        let generation = aidp_gateway_base::paths::configured_skill_generation(&root);
        let prompt = build_prompt(req, &context.engine, &generation);
        if chain_block.is_empty() {
            prompt
        } else {
            format!("{prompt}\n\n{chain_block}")
        }
    }

    /// The screened spec with what the chosen provider adds, and the environment it was built from.
    fn complete_spec(
        &self,
        req: &StartRequest,
        provider: &Arc<dyn AgentProvider>,
        screening_spec: AgentSpec,
    ) -> anyhow::Result<(Vec<(String, String)>, AgentSpec)> {
        let ask_questions = req.env.contains_key(aidp_util::env::RUN_ENV);
        let additional_allowed_tools = crate::rag_mcp::allowed_tools(req.rag_project.as_deref());

        let mut extra_env = self.child_environment(req)?;
        let env_remove = self.strip_foreign_env(provider, &mut extra_env);
        let additional_mcp_configuration = req
            .rag_project
            .as_deref()
            .and_then(|project| crate::rag_mcp::configuration(&extra_env, project))
            .map(Arc::new);
        let agent_spec = AgentSpec {
            agentic_method: true,
            additional_mcp_configuration,
            effort: req.effort.clone(),
            env: extra_env.iter().cloned().collect(),
            env_remove,
            headless: req.headless,
            fork_session: req.fork_session,
            additional_allowed_tools,
            add_dirs: req.add_dirs.clone(),
            ask_questions,
            ..screening_spec
        };
        Ok((extra_env, agent_spec))
    }

    /// The workspace of the launch, the stored one for a resumed session, with its branch.
    fn launch_workspace(
        &self,
        req: &StartRequest,
        context: &LaunchContext,
        origin: &Origin,
    ) -> anyhow::Result<ResolvedWorkspace> {
        let mut resolved = match &context.resuming {
            Some(record) => ResolvedWorkspace {
                workspace: record
                    .workspace
                    .clone()
                    .unwrap_or_else(|| project_workspace(&record.cwd)),
                warnings: record.warnings.clone(),
            },
            None => self.resolve_workspace(req, origin, &context.project)?,
        };
        let workspace = &mut resolved.workspace;
        if workspace.branch.is_none() {
            workspace.branch = aidp_core::vault::checked_out_branch(&workspace.path);
        }
        Ok(resolved)
    }

    /// Opens the session's MCP choice and, when the launch runs through the hub, gives it the hub.
    fn open_mcp_hub(
        &self,
        id: &str,
        req: &StartRequest,
        workspace: &Path,
        extra_env: &[(String, String)],
        agent_spec: &mut AgentSpec,
    ) -> anyhow::Result<()> {
        let workflow_servers = crate::mcp_workflow::session_servers(
            &self.mcp_hub,
            self.configured_skill_root().as_deref(),
            workspace,
            req.template_id.as_deref(),
            req.workflow_mcp.as_ref(),
        );
        self.mcp_hub.open(
            id,
            req.resume_from.as_deref(),
            &req.limits.denied_mcp_tools,
            &workflow_servers,
        )?;
        if !crate::mcp_hub_launch::wanted(req) {
            return Ok(());
        }
        let direct = self.mcp_catalog.get().and_then(|read| {
            crate::mcp_hub_launch::direct(&read(workspace), &self.mcp_hub.session(id))
        });
        let through_hub = direct.is_none();
        agent_spec.mcp_hub = direct
            .or_else(|| crate::mcp_hub_launch::configuration(extra_env, id, workspace))
            .map(Arc::new);
        if let Some(configuration) = &agent_spec.mcp_hub {
            self.mcp_hub.mark_hub(id)?;
            if req.headless || agent_spec.autonomous {
                let mode = agent_spec.permission_mode;
                let allowed = if through_hub {
                    crate::mcp_hub_launch::allowed_tools(mode)
                } else {
                    crate::mcp_hub_launch::direct_allowed_tools(configuration, mode)
                };
                agent_spec.additional_allowed_tools.extend(allowed);
            }
        }
        Ok(())
    }

    /// Queues the candidate or starts its agent and records the session as live, all under the
    /// admission lock so that two launches never take the same place.
    fn admit(
        &self,
        req: &StartRequest,
        context: &LaunchContext,
        existing: Option<QueuedLaunch>,
        candidate: LaunchCandidate,
    ) -> anyhow::Result<Admitted> {
        let LaunchCandidate {
            record: mut rec,
            workspace_key,
            agent_spec,
            provider,
            decision,
        } = candidate;
        let id = rec.id.clone();
        let resumes = context.resuming.is_some();

        let one_session_per_project_gate = lock(&self.admission);
        if self.shutting_down.load(Ordering::SeqCst) {
            drop(one_session_per_project_gate);
            return Err(aidp_core::domain_error::DomainError::ShuttingDown.into());
        }
        let read_only = agent_spec.permission_mode == PermissionMode::Plan;
        let queue_reason = self.queue_reason(
            &workspace_key,
            read_only,
            req.shared_writer_group.as_deref(),
        );
        if let Some(reason) = queue_reason {
            if let Some(entry) = existing {
                drop(one_session_per_project_gate);
                return Ok(Admitted::Queued(Box::new(QueuedLaunch {
                    workspace_key: Some(workspace_key),
                    ..entry
                })));
            }
            let entry = self.queue_launch(req, rec, workspace_key, reason)?;
            drop(one_session_per_project_gate);
            return Ok(Admitted::Queued(Box::new(entry)));
        }
        if existing.is_some() {
            self.mark_launching(&id, &rec, resumes)?;
        }

        let handle = self.start_agent(
            &id,
            req,
            &context.route_request,
            decision.as_ref(),
            &provider,
            agent_spec,
        )?;
        if existing.is_some() {
            if let Err(error) = self.confirm_started(&id, &handle) {
                drop(one_session_per_project_gate);
                self.emit_updated(&id);
                return Err(error);
            }
            if resumes {
                let _ = self.transition_best_effort(&id, SessionEvent::TurnEnded, |_| {});
            }
        }
        rec.status = SessionStatus::Running;
        let (events, control) = handle.split();
        let live = Arc::new(self.new_live(&id, control));
        if let Some(group) = req
            .shared_writer_group
            .as_ref()
            .filter(|name| !name.is_empty())
        {
            lock(&self.session_writer_groups).insert(id.clone(), group.clone());
        }
        if existing.is_none() {
            self.save(&rec);
            lock(&self.index).insert(id.clone(), Arc::new(rec.clone()));
        } else if let Some(stored) = self.snapshot(&id) {
            rec = stored;
        }
        if !resumes && rec.is_free_standing() {
            self.keep_launch_request(&id, req);
        }
        lock(&self.live).insert(id, live.clone());
        drop(one_session_per_project_gate);
        Ok(Admitted::Running(Box::new(rec), live, events))
    }

    /// Stores the launch as a `queued` session waiting for `reason`.
    fn queue_launch(
        &self,
        req: &StartRequest,
        rec: SessionRecord,
        workspace_key: String,
        reason: QueueReason,
    ) -> anyhow::Result<QueuedLaunch> {
        let entry = QueuedLaunch {
            id: rec.id.clone(),
            project_id: rec.project_id.clone(),
            project_name: rec.project_name.clone(),
            template_id: req.template_id.clone(),
            target: req.target.clone(),
            engine: rec.engine.clone(),
            priority: req.priority.unwrap_or(0),
            status: SessionStatus::Queued.as_str().to_string(),
            queued_at: rec.started_at.clone(),
            origin: rec.origin.clone(),
            workspace_key: Some(workspace_key),
            reason: Some(reason),
            request: serde_json::to_value(req)?,
        };
        let entry = self.queue.enqueue(entry, &rec)?;
        lock(&self.index).insert(rec.id.clone(), Arc::new(rec));
        Ok(entry)
    }

    /// Logs the routing decision of the launch and starts its agent; a failed start logs its outcome.
    fn start_agent(
        &self,
        id: &str,
        req: &StartRequest,
        route_request: &RouteRequest,
        decision: Option<&RoutingDecision>,
        provider: &Arc<dyn AgentProvider>,
        agent_spec: AgentSpec,
    ) -> anyhow::Result<aidp_agents::models::agent_handle::AgentHandle> {
        if let Some(decision) = decision {
            let run_id = req.env.get(aidp_util::env::RUN_ENV);
            self.record_decision(
                id,
                route_request,
                decision,
                Some(id),
                run_id.map(String::as_str),
            );
            lock(&self.routing).routed.insert(id.to_string());
        }
        provider.start(agent_spec).map_err(|error| {
            if decision.is_some() {
                lock(&self.routing).routed.remove(id);
                let line = crate::routing::outcome_record(
                    id,
                    provider.id(),
                    SessionStatus::Failed,
                    false,
                    None,
                );
                crate::routing::append_record(&self.state_dir, &line);
            }
            error.into()
        })
    }

    /// Gives the new agent its first message: the prompt, or the follow-up of a relaunch.
    fn send_opening(
        &self,
        req: &StartRequest,
        context: &LaunchContext,
        id: &str,
        live: &Live,
        workspace: &Path,
        prompt: &str,
    ) {
        if context.resuming.is_none() {
            if let Err(error) = crate::session_checkpoints::create_checkpoint_on(
                self.runner.as_ref(),
                workspace,
                id,
                1,
                prompt,
            ) {
                warn!(target: SESSIONS_LOG_TARGET, session = %id, %error, "cannot create initial checkpoint");
            }
            self.send_initial_prompt(id, live, prompt, &context.images);
        } else if let Some(text) = &req.follow_up {
            if let Err(error) = self.reply(id, &json!({ "text": text })) {
                warn!(target: SESSIONS_LOG_TARGET, session = %id, %error, "cannot send the message of a relaunch");
            }
        }
    }

    /// Reads the agent's events on their own thread until it exits, then finishes the session.
    fn spawn_pump(self: &Arc<Self>, id: String, live: Arc<Live>, events: Receiver<AgentEvent>) {
        let manager = self.clone();
        thread::spawn(move || {
            let (code, cancelled) = manager.pump_agent_events(&id, &live, events);
            manager.finish(&id, &live, code, cancelled);
        });
    }

    /// A launch that resumes a gateway session keeps its provider, MCP configuration and headless mode.
    fn inherit_from_parent(&self, req: &mut StartRequest) -> anyhow::Result<()> {
        if req.external != Some(true) {
            if let Some(parent) = req.resume_from.as_deref().and_then(|id| self.snapshot(id)) {
                let parent_provider = parent.provider.as_deref().unwrap_or(LEGACY_PROVIDER);
                if req.provider.as_deref().is_some_and(|provider| {
                    provider != parent_provider && provider != AUTO_PROVIDER
                }) {
                    bail!(crate::models::constants::session_resume::RESUME_PROVIDER_MISMATCH);
                }
                req.provider = Some(parent_provider.to_string());
                if req.limits.mcp_config_id.is_none() {
                    req.limits.mcp_config_id = parent.mcp_config_id;
                }
                req.headless |= parent.headless;
            }
        }
        Ok(())
    }

    /// What the launch takes from the session it continues: its place in the chain, the documents of
    /// its run and its budget cap.
    fn chain_to_parent(&self, id: &str, req: &StartRequest) -> anyhow::Result<ParentChain> {
        let mut chain = ParentChain {
            depth: None,
            block: String::new(),
            max_budget_usd: req.max_budget_usd,
        };
        if let Some(pid) = &req.context_from {
            if let Some(parent) = self.snapshot(pid) {
                let mut ancestry: Vec<String> = Vec::new();
                let mut cursor = Some(parent.clone());
                let mut steps = 0u32;
                let max_steps = max_chain_depth() + 2;
                while let Some(cur) = cursor {
                    ancestry.push(cur.id.clone());
                    steps += 1;
                    if steps > max_steps {
                        break;
                    }
                    cursor = match &cur.context_from {
                        Some(next_id) => self.snapshot(next_id),
                        None => None,
                    };
                }

                match decide_chain(id, &ancestry, parent.chain_depth.unwrap_or(0)) {
                    ChainDecision::Cycle(cycle_id) => {
                        bail!("cannot chain: cycle through session {cycle_id}");
                    }
                    ChainDecision::TooDeep { depth, max } => {
                        bail!("cannot chain: depth {depth} exceeds the maximum {max}");
                    }
                    ChainDecision::Admit { depth } => {
                        chain.depth = Some(depth);
                        chain.max_budget_usd =
                            inherit_budget(parent.max_budget_usd, req.max_budget_usd);
                        if let Some(run_ref) =
                            crate::runs::resolve_run(&parent.cwd, parent.workflow_run_id.as_deref())
                        {
                            if !crate::runs::run_is_gate_blocked(&run_ref.run_dir) {
                                if let Some(artefacts) =
                                    crate::runs::read_chain_artefacts(&run_ref.run_dir)
                                {
                                    chain.block = crate::runs::build_context_block(&artefacts);
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(chain)
    }

    /// The variables the session gets on top of the daemon's; the later ones win.
    fn child_environment(&self, req: &StartRequest) -> anyhow::Result<Vec<(String, String)>> {
        let gates: Vec<&str> = req
            .auto_approve_gates
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(String::as_str)
            .filter(|g| !g.trim().is_empty())
            .collect();
        let mut extra_env: Vec<(String, String)> = Vec::new();
        if !gates.is_empty() {
            extra_env.push((AUTO_APPROVE_GATES_ENV.to_string(), gates.join(",")));
        }
        let runtime_environment = self.runtime_environment();
        let configured_binary = runtime_environment.get(aidp_util::env::AIDP_BIN_ENV);
        if let Some(binary) = configured_binary {
            extra_env.extend(crate::aidp_bin::resolve_child_env(
                Some(binary.into()),
                std::env::current_exe(),
                runtime_environment
                    .get(crate::aidp_bin::PATH_ENV)
                    .map(Into::into),
            )?);
        } else {
            extra_env.extend(crate::aidp_bin::child_env_from_process()?);
        }
        extra_env.extend(req.env.iter().map(|(k, v)| (k.clone(), v.clone())));
        if let Some(environment) = lock(&self.runtime_environment).as_ref() {
            extra_env.extend(
                environment
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone())),
            );
        }
        if req.headless {
            use aidp_gateway_base::models::constants::launch_policy::HEADLESS_SESSION_VALUE;
            use aidp_util::env::HEADLESS_SESSION_ENV;
            extra_env.push((
                HEADLESS_SESSION_ENV.to_string(),
                HEADLESS_SESSION_VALUE.to_string(),
            ));
        }
        Ok(extra_env)
    }

    /// Why the launch must wait: its lane is taken, or the daemon runs as many sessions as it may.
    fn queue_reason(
        &self,
        workspace_key: &str,
        read_only: bool,
        writer_group: Option<&str>,
    ) -> Option<QueueReason> {
        let (writer_keys, read_only_keys) = self.running_lane_keys();
        let live_sessions = lock(&self.live).len();
        let gateway = aidp_core::settings::current().gateway.clone();
        let lane_busy = crate::queue::admit_lane(
            crate::models::lane_request::LaneRequest {
                workspace_key,
                read_only,
                shared_writer_group: writer_group,
            },
            &writer_keys,
            &read_only_keys,
            gateway.read_only_sessions(),
        ) == Admission::Queue;
        if lane_busy {
            return Some(crate::queue::queue_reason(read_only));
        }
        let full = crate::queue::admit_global(live_sessions, gateway.max_live_sessions())
            == Admission::Queue;
        full.then_some(QueueReason::GlobalCeiling)
    }

    /// Moves a queued session to `starting`. A resumed one keeps what it stored, a new one takes
    /// `rec` but for the prompt, the title and the marks set while it waited.
    fn mark_launching(
        &self,
        id: &str,
        rec: &SessionRecord,
        keep_stored: bool,
    ) -> anyhow::Result<()> {
        let mut launching = rec.clone();
        launching.status = SessionStatus::Starting;
        let launched = self.transition(id, SessionEvent::Launch, |stored| {
            if keep_stored {
                stored.cost_base_usd = stored.cost_usd;
                for warning in &launching.warnings {
                    if !stored.warnings.contains(warning) {
                        stored.warnings.push(warning.clone());
                    }
                }
                return;
            }
            let (prompt, inputs, title) = (
                std::mem::take(&mut stored.prompt),
                stored.inputs.take(),
                stored.title.take(),
            );
            let (pinned, archived, unread) = (stored.pinned, stored.archived, stored.unread);
            *stored = launching;
            stored.prompt = prompt;
            stored.inputs = inputs;
            stored.title = title;
            (stored.pinned, stored.archived, stored.unread) = (pinned, archived, unread);
        });
        match launched {
            Some(Ok(_)) => Ok(()),
            Some(Err(SessionReject::NotSaved)) => bail!(LAUNCH_NOT_SAVED),
            _ => bail!(CarriedError::new(SessionError::QueuedSessionGone)),
        }
    }

    /// Records that the process of a queued session runs, or stops it when the session is gone.
    fn confirm_started(
        &self,
        id: &str,
        handle: &aidp_agents::models::agent_handle::AgentHandle,
    ) -> anyhow::Result<()> {
        let started = self.transition(id, SessionEvent::Started, |_| {});
        if !matches!(started, Some(Ok(_))) {
            let _ = handle.cancel();
            let _ = handle.wait();
            let exited = SessionEvent::Exited { success: false };
            let _ = self.transition_best_effort(id, exited, |_| {});
            match started {
                Some(Err(SessionReject::NotSaved)) => bail!(LAUNCH_NOT_SAVED),
                _ => bail!(CarriedError::new(SessionError::QueuedSessionGone)),
            }
        }
        Ok(())
    }

    fn new_live(&self, id: &str, control: Arc<dyn AgentControl>) -> Live {
        let logged =
            read_jsonl_page::<serde::de::IgnoredAny>(&self.events_file(id), None, 0, usize::MAX)
                .lines;
        Live {
            held: Mutex::default(),
            handle: Mutex::new(Some(control)),
            events: Mutex::new(crate::models::event_window::EventWindow::starting_at(
                logged,
            )),
            open_subagents: Mutex::default(),
            log: Mutex::new(crate::models::event_log::EventLog::new(
                self.events_file(id),
            )),
            last_turn_error: AtomicBool::new(false),
            provider_error: Mutex::new(None),
            workflow_runs: Mutex::new(HashSet::new()),
            workflow_stop: Arc::new(AtomicBool::new(false)),
            image_paths: Mutex::new(HashSet::new()),
            message_text: Mutex::new((None, String::new())),
            permission_requests: Mutex::new(std::collections::VecDeque::new()),
            question_queue: Default::default(),
        }
    }

    pub fn start(self: &Arc<Self>, req: StartRequest) -> anyhow::Result<Launch> {
        let id = new_id();
        let launched = self
            .store_launch_files(&id, req)
            .and_then(|req| self.launch(id.clone(), req, None));
        if launched.is_err() {
            self.remove_session_files(&id);
        }
        launched
    }

    /// Saves the files of `req` as uploads of session `id` and lists their paths in its prompt.
    fn store_launch_files(&self, id: &str, mut req: StartRequest) -> anyhow::Result<StartRequest> {
        if req.files.is_empty() {
            let blank = req
                .prompt
                .as_deref()
                .is_none_or(|text| text.trim().is_empty());
            if blank && !req.attachments.is_empty() {
                req.prompt = Some(IMAGES_ONLY_PROMPT.to_string());
            }
            return Ok(req);
        }
        let mut lines = vec!["Fichiers joints :".to_string()];
        for file in std::mem::take(&mut req.files) {
            let path = self.write_upload(id, &file.filename, &file.data_base64)?;
            lines.push(format!("- {}", path.display()));
        }
        let text = req.prompt.take().unwrap_or_default();
        req.prompt = Some(
            format!("{}\n\n{}", text.trim(), lines.join("\n"))
                .trim()
                .to_string(),
        );
        Ok(req)
    }

    /// Keeps `req` without its images and the prompt and inputs the cold row already holds, so a clean restart can
    /// relaunch the session; a failure only makes it not resumable.
    pub(super) fn keep_launch_request(&self, id: &str, req: &StartRequest) {
        let slim = StartRequest {
            prompt: None,
            inputs: None,
            attachments: Vec::new(),
            ..req.clone()
        };
        let kept = serde_json::to_value(slim)
            .map_err(anyhow::Error::from)
            .and_then(|value| crate::session_db::save_launch_request(&self.database, id, &value));
        if !matches!(kept, Ok(true)) {
            warn!(target: SESSIONS_LOG_TARGET, session = %id, "launch request not kept: the session cannot resume after a restart");
        }
    }

    /// Sends the first prompt once the session is live, before its events are read; a failure becomes an error event.
    pub(super) fn send_initial_prompt(
        &self,
        id: &str,
        live: &Live,
        prompt: &str,
        images: &[AgentImage],
    ) {
        let sent = Self::with_agent(live, |handle| {
            if images.is_empty() {
                handle.send_prompt(prompt)
            } else {
                handle.send_message(prompt, images)
            }
        });
        if let Err(error) = sent {
            self.push_event(id, live, json!({ "kind": SessionEventKind::Error, "message": format!("{INITIAL_PROMPT_FAILED}: {error}") }));
        } else if !images.is_empty() {
            self.push_images(id, live, None, None, images, "");
        }
    }

    /// The provider session id to resume: a gateway session's, or an external one the provider finds.
    pub(super) fn resume_session_id(
        &self,
        provider: &Arc<dyn AgentProvider>,
        req: &StartRequest,
        project: &crate::projects::Project,
    ) -> anyhow::Result<Option<String>> {
        let external = req.external == Some(true);
        let Some(resume_from) = req.resume_from.as_deref() else {
            if external {
                bail!(MISSING_RESUME_ID_MESSAGE);
            }
            return Ok(None);
        };
        if !provider.capabilities().resume {
            bail!(crate::models::constants::session_resume::RESUME_UNSUPPORTED);
        }
        if !external {
            let record = self
                .snapshot(resume_from)
                .ok_or_else(|| anyhow!(crate::models::constants::session_resume::RESUME_MISSING))?;
            return crate::session_resume::resumable_session_id(&record, provider).map(Some);
        }
        let session_id = provider.find_session(&project.path, resume_from)?;
        provider.validate_session_id(&session_id)?;
        Ok(Some(session_id))
    }

    /// The provider, concrete model and matrix decision, if any, of a launch with model tier `tier`;
    /// the launch logs the decision once it starts. One that `resumes` a session keeps its provider.
    pub(super) fn resolve_launch_provider(
        &self,
        tier: Option<&str>,
        provider_override: Option<&str>,
        route: &RouteRequest,
        screen: Option<&AgentSpec>,
        resumes: bool,
    ) -> anyhow::Result<LaunchProvider> {
        if let Some(error) = lock(&self.providers_error).as_deref() {
            if !provider_override.is_some_and(|id| BUILTIN_PROVIDERS.contains(&id)) {
                return Err(AgentError::Config(format!(
                    "{}: {error}",
                    "config.json providers or routing cannot be read, so this launch is refused; fix the file or name a built-in provider"
                ))
                .into());
            }
        }
        let request = ResolveRequest {
            role: route.role.clone(),
            tier: tier.map(str::to_string),
            launch_override: provider_override.map(str::to_string),
            fallback_on_unavailable: !resumes && screen.is_some_and(|spec| spec.autonomous),
            ..ResolveRequest::default()
        };
        let config = lock(&self.providers_config);
        let signals = self.launch_signals(screen.is_some_and(|spec| spec.autonomous));
        let refuses = |id: &str| {
            let spec = screen?;
            let provider = lock(&self.providers).get(id).cloned()?;
            provider
                .validate_spec(spec)
                .err()
                .map(|error| format!("{}: {error}", "refuses this launch"))
        };
        let (resolved, decision) = resolve_screened(&request, route, &config, &signals, &refuses)?;
        let provider = lock(&self.providers)
            .get(&resolved.provider)
            .cloned()
            .ok_or(AgentError::UnknownProvider {
                name: resolved.provider,
                origin: resolved.origin,
            })?;
        Ok(LaunchProvider {
            provider,
            model: resolved.model,
            decision,
        })
    }
}

/// What admission leaves of a launch: its place in the queue, or the session that now runs.
enum Admitted {
    Queued(Box<QueuedLaunch>),
    Running(Box<SessionRecord>, Arc<Live>, Receiver<AgentEvent>),
}

/// What a launch takes from the session it continues.
struct ParentChain {
    depth: Option<u32>,
    block: String,
    max_budget_usd: Option<f64>,
}

/// The first prompt of `record`, or its id once the purge dropped it: a launch needs one, the agent never gets it again.
pub(super) fn kept_prompt(record: &SessionRecord) -> Option<String> {
    let kept = Some(&record.prompt).filter(|prompt| !prompt.trim().is_empty());
    Some(kept.unwrap_or(&record.id).clone())
}

/// Replays the launch a stopped session stored: its own prompt, provider and what is left to spend.
fn replay_stored_launch(req: &mut StartRequest, record: &SessionRecord) {
    req.resume_from = None;
    req.external = None;
    req.context_from = None;
    req.prompt = kept_prompt(record);
    req.inputs = record.inputs.clone();
    req.provider = record.provider.clone();
    req.permission_mode = record
        .effective_permission_mode
        .clone()
        .filter(|mode| PermissionMode::parse(mode).is_some())
        .or(req.permission_mode.take());
    req.max_budget_usd = record
        .max_budget_usd
        .map(|max| (max - record.cost_usd.unwrap_or(0.0)).max(0.0));
}

/// The engine and the images of a launch whose request is complete and valid.
pub(super) fn checked_launch(req: &StartRequest) -> anyhow::Result<(String, Vec<AgentImage>)> {
    let engine = req
        .engine
        .clone()
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| {
            if req.template_id.is_some() {
                ENGINE_WORKFLOW.to_string()
            } else {
                ENGINE_PROMPT.to_string()
            }
        });
    if engine != ENGINE_PROMPT
        && req
            .template_id
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .is_none()
    {
        bail!("templateId is required");
    }
    let images = crate::attachments::validate_and_build(&req.attachments)
        .map_err(|error| anyhow::Error::new(ApiRefusal::from(error)))?;
    if engine == ENGINE_PROMPT
        && req
            .prompt
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .is_none()
    {
        bail!("prompt is required");
    }
    if let Some(m) = req.permission_mode.as_deref().filter(|m| !m.is_empty()) {
        validate_permission_mode(m)?;
    }
    if let Some(e) = req.effort.as_deref().filter(|e| !e.is_empty()) {
        validate_effort(e)?;
    }
    if let Some(m) = req.model.as_deref().filter(|m| !m.is_empty()) {
        validate_model(m)?;
    }
    if req.max_budget_usd.is_some_and(|cap| cap <= 0.0) {
        bail!("maxBudgetUsd must be greater than 0");
    }
    Ok((engine, images))
}

/// The spec holding only what the request restricts.
fn limits_spec(req: &StartRequest) -> AgentSpec {
    AgentSpec {
        mcp_servers: req.limits.mcp_servers.clone(),
        denied_shell_commands: req.limits.denied_shell_commands.clone(),
        denied_mcp_tools: req.limits.denied_mcp_tools.clone(),
        ..AgentSpec::default()
    }
}

/// The record of a session about to be admitted, `queued` until it starts.
fn new_record(req: &StartRequest, facts: RecordFacts<'_>) -> SessionRecord {
    let auto_close = req
        .auto_close
        .or_else(|| crate::general_settings::auto_close(&crate::general_settings::stored()))
        .unwrap_or(!facts.origin.is(OriginKind::Ui));
    SessionRecord {
        mcp_config_id: req.limits.mcp_config_id.clone(),
        id: facts.id.to_string(),
        provider: Some(facts.provider.id().to_string()),
        provider_session_id: None,
        project_id: facts.project.id.clone(),
        project_name: facts.project.name.clone(),
        cwd: facts.workspace.path.to_string_lossy().to_string(),
        engine: facts.engine.to_string(),
        template_id: req.template_id.clone(),
        target: req.target.clone(),
        inputs: req.inputs.clone(),
        prompt: facts.prompt.to_string(),
        permission_mode: facts.agent_spec.permission_mode.as_wire_str().to_string(),
        effective_permission_mode: None,
        model: facts
            .provider
            .launched_model(facts.agent_spec.model.as_deref(), req.effort.as_deref())
            .or_else(|| req.model.clone()),
        effort: req.effort.clone(),
        max_budget_usd: facts.agent_spec.max_budget_usd,
        status: SessionStatus::Queued,
        started_at: now_iso(),
        ended_at: None,
        last_activity_at: None,
        exit_code: None,
        claude_session_id: None,
        resumed_from: req.resume_from.clone(),
        resumed: false,
        cost_usd: None,
        cost_base_usd: None,
        turns: 0,
        last_text: None,
        pending_question: None,
        origin: facts.origin.clone(),
        automation_id: req.automation_id.clone(),
        automation_run_id: req.automation_run_id.clone(),
        workflow_run_id: None,
        event_count: 0,
        auto_close,
        usage: None,
        title: resolve_title(req),
        pinned: false,
        archived: false,
        unread: false,
        color: None,
        icon: None,
        start_sha: crate::changes::head(&facts.workspace.path),
        context_from: req.context_from.clone(),
        chain_depth: facts.chain_depth,
        workspace: Some(facts.workspace.clone()),
        warnings: facts.warnings,
        headless: req.headless,
        context: None,
        tasks: Vec::new(),
    }
}

/// What the routing matrix reads of a launch.
fn route_request(req: &StartRequest) -> RouteRequest {
    RouteRequest {
        role: req
            .route_role
            .clone()
            .unwrap_or_else(|| AgentRole::Executor.as_str().to_string()),
        tier: req.model.clone().filter(|model| !model.is_empty()),
        kind: if req.route_stage.is_some() {
            RouteKind::Stage
        } else {
            RouteKind::Session
        },
        template: req.template_id.clone(),
        stage: req.route_stage.clone(),
        prompt_chars: req.prompt.as_deref().map_or(0, |text| text.chars().count()),
        text: req.prompt.clone().unwrap_or_default(),
    }
}

/// The project of a launch: the registered `projectId`, else the project holding the workspace
/// path (or its main git root), else an ad-hoc project for that folder.
pub(super) fn launch_project(
    projects: &crate::projects::Projects,
    req: &StartRequest,
) -> anyhow::Result<crate::projects::Project> {
    if !req.project_id.trim().is_empty() {
        return projects.get(&req.project_id).ok_or_else(|| {
            aidp_core::domain_error::DomainError::NotFound(PROJECT_NOT_FOUND.to_string()).into()
        });
    }
    let path = match &req.workspace {
        Some(WorkspaceRequest {
            kind: WorkspaceKind::Path,
            path: Some(path),
            ..
        }) if !path.trim().is_empty() => path.trim(),
        _ => bail!(project_const::PROJECT_OR_WORKSPACE_REQUIRED),
    };
    let list = projects.list();
    let holding = |wanted: &str| {
        list.iter()
            .filter(|project| {
                let root = path_key(&project.path);
                !root.is_empty() && path_under(wanted, &root).is_some()
            })
            .max_by_key(|project| project.path.len())
            .cloned()
    };
    let root = aidp_core::vault::main_worktree_root(Path::new(path));
    Ok(holding(&path_key(path))
        .or_else(|| holding(&path_key(&root.to_string_lossy())))
        .unwrap_or_else(|| crate::projects::Project {
            id: String::new(),
            name: Path::new(path).file_name().map_or_else(
                || path.to_string(),
                |name| name.to_string_lossy().into_owned(),
            ),
            path: path.to_string(),
            runs_count: 0,
            test_checkout: None,
        }))
}
