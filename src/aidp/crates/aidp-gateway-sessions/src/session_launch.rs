//! The launch side of the session manager: `start`, provider resolution, admission and spawn.

use super::*;
use crate::models::constants::session_elements::{IMAGES_ONLY_PROMPT, UPLOADED_FILES_HEADING};
use crate::models::constants::session_project as project_const;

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
        AgentSpec {
            mcp_servers: req.mcp_servers.clone(),
            denied_shell_commands: req.denied_shell_commands.clone(),
            denied_mcp_tools: req.denied_mcp_tools.clone(),
            ..AgentSpec::default()
        }
        .validate_policy()?;
        let resuming = existing
            .as_ref()
            .and_then(|entry| self.snapshot(&entry.id))
            .filter(|record| record.resumed);
        if let Some(record) = &resuming {
            replay_stored_launch(&mut req, record);
        }
        self.inherit_from_parent(&mut req)?;
        let mcp_configuration = self
            .mcp_configurations
            .resolve(req.mcp_config_id.as_deref())?;
        let project = launch_project(&self.projects, &req)?;
        let (engine, images) = checked_launch(&req)?;
        let route_request = route_request(&req);
        let permission_mode = launch_permission_mode(req.permission_mode.as_deref(), req.headless)?;
        let profile = SessionProfile::from_env(&req.env);
        let allowed_push_branch = req
            .env
            .get(ALLOWED_PUSH_BRANCH_ENV)
            .filter(|_| profile == SessionProfile::Autonomous)
            .cloned();
        let screening_spec = AgentSpec {
            permission_mode,
            mcp_configuration: mcp_configuration.clone(),
            strict_mcp_config: req.strict_mcp_config,
            mcp_servers: req.mcp_servers.clone(),
            denied_shell_commands: req.denied_shell_commands.clone(),
            denied_mcp_tools: req.denied_mcp_tools.clone(),
            max_budget_usd: req.max_budget_usd,
            allowed_tools: req.allowed_tools.clone(),
            autonomous: profile == SessionProfile::Autonomous,
            allowed_push_branch: allowed_push_branch.clone(),
            ..AgentSpec::default()
        };
        let LaunchProvider {
            provider,
            model: launch_model,
            decision,
        } = self.resolve_launch_provider(
            req.model.as_deref().filter(|m| !m.is_empty()),
            req.provider.as_deref().filter(|p| !p.is_empty()),
            &route_request,
            Some(&screening_spec),
            resuming.is_some() || req.resume_from.is_some(),
        )?;
        if !images.is_empty() && !provider.capabilities().images {
            bail!(crate::models::constants::launch_policy::IMAGES_UNSUPPORTED);
        }
        let resume_session_id = match &resuming {
            Some(record) => Some(Self::own_session_id(&provider, record)?),
            None => self.resume_session_id(&provider, &req, &project)?,
        };

        let span = tracing::Span::current();
        span.record(FIELD_SESSION_ID, id.as_str());
        if let Some(ticket_key) = req.origin.as_ref().and_then(|o| o.r#ref.as_deref()) {
            span.record(FIELD_TICKET_KEY, ticket_key);
        }

        let chain = self.chain_to_parent(&id, &req)?;
        let generation = self
            .runtime_environment()
            .get(SKILL_ROOT_ENV)
            .map(|root| crate::paths::configured_skill_generation(Path::new(root)))
            .unwrap_or_else(skill_generation);
        let prompt = build_prompt(&req, &engine, &generation);
        let prompt = if chain.block.is_empty() {
            prompt
        } else {
            format!("{prompt}\n\n{}", chain.block)
        };
        let mode = permission_mode.as_wire_str().to_string();
        let origin = req
            .origin
            .clone()
            .unwrap_or_else(|| Origin::new(OriginKind::Api.as_str()));
        let auto_close = req
            .auto_close
            .or_else(|| crate::general_settings::auto_close(&crate::general_settings::stored()))
            .unwrap_or(!origin.is(OriginKind::Ui));

        let ask_questions = req
            .env
            .contains_key(crate::models::constants::agent_jobs::ENV_RUN);
        let additional_allowed_tools = crate::rag_mcp::allowed_tools(req.rag_project.as_deref());

        let mut extra_env = self.child_environment(&req)?;
        let env_remove = self.strip_foreign_env(&provider, &mut extra_env);
        let additional_mcp_configuration = req
            .rag_project
            .as_deref()
            .and_then(|project| crate::rag_mcp::configuration(&extra_env, project))
            .map(Arc::new);
        let mut agent_spec = AgentSpec {
            agentic_method: true,
            mcp_configuration,
            additional_mcp_configuration,
            model: launch_model,
            effort: req.effort.clone(),
            env: extra_env.iter().cloned().collect(),
            env_remove,
            permission_mode,
            headless: req.headless,
            resume_session_id,
            fork_session: req.fork_session,
            max_budget_usd: chain.max_budget_usd,
            allowed_tools: req.allowed_tools.clone(),
            additional_allowed_tools,
            add_dirs: req.add_dirs.clone(),
            strict_mcp_config: req.strict_mcp_config,
            mcp_servers: req.mcp_servers.clone(),
            denied_shell_commands: req.denied_shell_commands.clone(),
            denied_mcp_tools: req.denied_mcp_tools.clone(),
            ask_questions,
            autonomous: profile == SessionProfile::Autonomous,
            allowed_push_branch,
            ..AgentSpec::default()
        };
        provider.validate_spec(&agent_spec)?;
        let unenforced = provider.unenforced_restrictions(&agent_spec);

        let resolved = match &resuming {
            Some(record) => ResolvedWorkspace {
                workspace: record
                    .workspace
                    .clone()
                    .unwrap_or_else(|| project_workspace(&record.cwd)),
                warnings: record.warnings.clone(),
            },
            None => self.resolve_workspace(&req, &origin, &project)?,
        };
        let mut workspace = resolved.workspace;
        if workspace.branch.is_none() {
            workspace.branch = aidp_core::vault::checked_out_branch(&workspace.path);
        }
        agent_spec.work_dir.clone_from(&workspace.path);
        let workflow_servers = crate::mcp_workflow::session_servers(
            &self.mcp_hub,
            self.configured_skill_root().as_deref(),
            &workspace.path,
            req.template_id.as_deref(),
            req.workflow_mcp.as_ref(),
        );
        self.mcp_hub.open(
            &id,
            req.resume_from.as_deref(),
            &req.denied_mcp_tools,
            &workflow_servers,
        )?;
        if crate::mcp_hub_launch::wanted(&req) {
            let direct = self.mcp_catalog.get().and_then(|read| {
                crate::mcp_hub_launch::direct(&read(&workspace.path), &self.mcp_hub.session(&id))
            });
            let through_hub = direct.is_none();
            agent_spec.mcp_hub = direct
                .or_else(|| crate::mcp_hub_launch::configuration(&extra_env, &id, &workspace.path))
                .map(Arc::new);
            if let Some(configuration) = &agent_spec.mcp_hub {
                self.mcp_hub.mark_hub(&id)?;
                if req.headless || profile == SessionProfile::Autonomous {
                    let allowed = if through_hub {
                        crate::mcp_hub_launch::allowed_tools(permission_mode)
                    } else {
                        crate::mcp_hub_launch::direct_allowed_tools(configuration, permission_mode)
                    };
                    agent_spec.additional_allowed_tools.extend(allowed);
                }
            }
        }
        if resuming.is_some() && !workspace.path.is_dir() {
            bail!(crate::models::constants::session_resume::RESUME_WORKSPACE_GONE);
        }
        let workspace_key = workspace.key();
        let start_sha = crate::changes::head(&workspace.path);
        let mut warnings = resolved.warnings;
        for rule in unenforced {
            if !warnings.contains(&rule) {
                warnings.push(rule);
            }
        }
        let mut rec = SessionRecord {
            mcp_config_id: req.mcp_config_id.clone(),
            id: id.clone(),
            provider: Some(provider.id().to_string()),
            provider_session_id: None,
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            cwd: workspace.path.to_string_lossy().to_string(),
            engine: engine.clone(),
            template_id: req.template_id.clone(),
            target: req.target.clone(),
            inputs: req.inputs.clone(),
            prompt: prompt.clone(),
            permission_mode: mode.clone(),
            effective_permission_mode: None,
            model: provider
                .launched_model(agent_spec.model.as_deref(), req.effort.as_deref())
                .or_else(|| req.model.clone()),
            effort: req.effort.clone(),
            max_budget_usd: chain.max_budget_usd,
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
            origin: origin.clone(),
            automation_id: req.automation_id.clone(),
            automation_run_id: req.automation_run_id.clone(),
            workflow_run_id: None,
            event_count: 0,
            auto_close,
            usage: None,
            title: resolve_title(&req),
            pinned: false,
            archived: false,
            unread: false,
            color: None,
            icon: None,
            start_sha,
            context_from: req.context_from.clone(),
            chain_depth: chain.depth,
            workspace: Some(workspace.clone()),
            warnings,
            headless: req.headless,
            context: None,
            tasks: Vec::new(),
        };
        rec.use_plain_paths();

        let one_session_per_project_gate = lock(&self.admission);
        if self.shutting_down.load(Ordering::SeqCst) {
            drop(one_session_per_project_gate);
            return Err(aidp_core::DomainError::ShuttingDown.into());
        }
        let read_only = permission_mode == PermissionMode::Plan;
        let queue_reason = self.queue_reason(
            &workspace_key,
            read_only,
            req.shared_writer_group.as_deref(),
        );
        if let Some(reason) = queue_reason {
            if let Some(entry) = existing {
                drop(one_session_per_project_gate);
                return Ok(Launch::Queued(Box::new(QueuedLaunch {
                    workspace_key: Some(workspace_key),
                    ..entry
                })));
            }
            let entry = QueuedLaunch {
                id: id.clone(),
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
                request: serde_json::to_value(&req)?,
            };
            let entry = self.queue.enqueue(entry, &rec)?;
            lock(&self.index).insert(id, Arc::new(rec));
            drop(one_session_per_project_gate);
            return Ok(Launch::Queued(Box::new(entry)));
        }
        if existing.is_some() {
            self.mark_launching(&id, &rec, resuming.is_some())?;
        }

        if let Some(decision) = &decision {
            let run_id = req.env.get(crate::models::constants::agent_jobs::ENV_RUN);
            self.record_decision(
                &id,
                &route_request,
                decision,
                Some(&id),
                run_id.map(String::as_str),
            );
            lock(&self.routing).routed.insert(id.clone());
        }
        let handle = match provider.start(agent_spec) {
            Ok(handle) => handle,
            Err(error) => {
                if decision.is_some() {
                    lock(&self.routing).routed.remove(&id);
                    let line = crate::routing::outcome_record(
                        &id,
                        provider.id(),
                        SessionStatus::Failed,
                        false,
                        None,
                    );
                    crate::routing::append_record(&self.state_dir, &line);
                }
                return Err(error.into());
            }
        };
        if existing.is_some() {
            if let Err(error) = self.confirm_started(&id, &handle) {
                drop(one_session_per_project_gate);
                self.emit_updated(&id);
                return Err(error);
            }
            if resuming.is_some() {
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
        if resuming.is_none() && rec.is_free_standing() {
            self.keep_launch_request(&id, &req);
        }
        lock(&self.live).insert(id.clone(), live.clone());
        drop(one_session_per_project_gate);

        self.bus.emit(EVENT_STARTED, Self::summary(&rec));

        if resuming.is_none() {
            if let Err(error) = crate::session_checkpoints::create_checkpoint_on(
                self.runner.as_ref(),
                &workspace.path,
                &id,
                1,
                &prompt,
            ) {
                warn!(target: SESSIONS_LOG_TARGET, session = %id, %error, "cannot create initial checkpoint");
            }
            self.send_initial_prompt(&id, &live, &prompt, &images);
        } else if let Some(text) = &req.follow_up {
            if let Err(error) = self.reply(&id, &json!({ "text": text })) {
                warn!(target: SESSIONS_LOG_TARGET, session = %id, %error, "cannot send the message of a relaunch");
            }
        }
        {
            let (mgr, live2, id2) = (self.clone(), live.clone(), id.clone());
            thread::spawn(move || {
                let (code, cancelled) = mgr.pump_agent_events(&id2, &live2, events);
                mgr.finish(&id2, &live2, code, cancelled);
            });
        }
        Ok(Launch::Started(Box::new(rec)))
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
                if req.mcp_config_id.is_none() {
                    req.mcp_config_id = parent.mcp_config_id;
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
                while let Some(cur) = cursor {
                    ancestry.push(cur.id.clone());
                    steps += 1;
                    if steps > max_chain_depth() + 2 {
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
        let configured_binary = runtime_environment.get(crate::aidp_bin::AIDP_BIN_ENV);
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
            use crate::models::constants::launch_policy::{
                HEADLESS_SESSION_ENV, HEADLESS_SESSION_VALUE,
            };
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
    ) -> Option<crate::models::enums::queue_reason::QueueReason> {
        let (writer_keys, read_only_keys) = self.running_lane_keys();
        let live_sessions = lock(&self.live).len();
        let gateway = aidp_core::settings::current().gateway.clone();
        let lane_busy = crate::queue::admit_lane(
            workspace_key,
            read_only,
            writer_group,
            &writer_keys,
            &read_only_keys,
            gateway.read_only_sessions(),
        ) == Admission::Queue;
        if lane_busy {
            return Some(crate::queue::queue_reason(read_only));
        }
        let full = crate::queue::admit_global(live_sessions, gateway.max_live_sessions())
            == Admission::Queue;
        full.then_some(crate::models::enums::queue_reason::QueueReason::GlobalCeiling)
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
            _ => bail!(QUEUED_SESSION_GONE),
        }
    }

    /// Records that the process of a queued session runs, or stops it when the session is gone.
    fn confirm_started(&self, id: &str, handle: &aidp_agents::AgentHandle) -> anyhow::Result<()> {
        let started = self.transition(id, SessionEvent::Started, |_| {});
        if !matches!(started, Some(Ok(_))) {
            let _ = handle.cancel();
            let _ = handle.wait();
            let exited = SessionEvent::Exited { success: false };
            let _ = self.transition_best_effort(id, exited, |_| {});
            match started {
                Some(Err(SessionReject::NotSaved)) => bail!(LAUNCH_NOT_SAVED),
                _ => bail!(QUEUED_SESSION_GONE),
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
            events: Mutex::new(crate::models::EventWindow::starting_at(logged)),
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
        let mut lines = vec![UPLOADED_FILES_HEADING.to_string()];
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
            let inline: Vec<crate::session_images::InlineImage> =
                images.iter().map(Into::into).collect();
            self.push_images(id, live, None, None, &inline, "");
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
        let session_id = if external {
            provider
                .find_session(&project.path, resume_from)
                .map_err(session_error)?
        } else {
            self.snapshot(resume_from)
                .and_then(|record| record.session_id_for_resume())
                .ok_or_else(|| anyhow!(crate::models::constants::session_resume::RESUME_MISSING))?
        };
        provider
            .validate_session_id(&session_id)
            .map_err(session_error)?;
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
                    crate::models::constants::launch_policy::PROVIDERS_REFUSED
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
            provider.validate_spec(spec).err().map(|error| {
                format!(
                    "{}: {error}",
                    crate::models::constants::launch_policy::ROUTING_REFUSED
                )
            })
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

fn comparable_path(path: &str) -> String {
    let slashed = path.replace(project_const::BACKSLASH, &project_const::SLASH.to_string());
    let trimmed = slashed.trim_end_matches(project_const::SLASH);
    trimmed
        .strip_prefix(project_const::VERBATIM_PREFIX)
        .unwrap_or(trimmed)
        .to_lowercase()
}

fn is_inside(path: &str, root: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with(project_const::SLASH))
}

/// The project of a launch: the registered `projectId`, else the project holding the workspace
/// path (or its main git root), else an ad-hoc project for that folder.
pub(super) fn launch_project(
    projects: &crate::projects::Projects,
    req: &StartRequest,
) -> anyhow::Result<crate::projects::Project> {
    if !req.project_id.trim().is_empty() {
        return projects.get(&req.project_id).ok_or_else(|| {
            aidp_core::DomainError::NotFound(project_const::PROJECT_NOT_FOUND.to_string()).into()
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
            .filter(|project| is_inside(wanted, &comparable_path(&project.path)))
            .max_by_key(|project| project.path.len())
            .cloned()
    };
    let root = aidp_core::vault::main_worktree_root(Path::new(path));
    Ok(holding(&comparable_path(path))
        .or_else(|| holding(&comparable_path(&root.to_string_lossy())))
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
