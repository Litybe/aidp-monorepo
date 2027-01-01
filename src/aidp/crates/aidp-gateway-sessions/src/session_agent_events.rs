//! The agent-event side of the session manager: the pump, event application, questions and permissions.

use super::*;
use crate::models::object_view::ObjectView;
use crate::models::question_text::QuestionText;
use crate::models::reply_answer::ReplyAnswer;
use aidp_gateway_base::models::constants::session_events::ACTIVITY_KINDS;
use aidp_gateway_base::models::pending_question::PendingQuestion;
use aidp_gateway_base::models::token_totals::TokenTotals;

const LAST_TEXT_MAX_CHARS: usize = 400;

/// `event` marked as produced under the sub-agent tool use `parent`.
fn nested(mut event: Value, parent: Option<&str>) -> Value {
    if let Some(parent) = parent {
        event["parentToolUseId"] = json!(parent);
    }
    event
}

/// Appends `text` to the message streamed under `parent`, keeping its tail; true when it is a new one.
fn accumulate_message(live: &Live, parent: Option<&str>, text: &str) -> (String, bool) {
    let mut acc = lock(&live.message_text);
    let switched = acc.0.as_deref() != parent;
    if switched {
        *acc = (parent.map(str::to_string), String::new());
    }
    acc.1.push_str(text);
    let excess = acc.1.len().saturating_sub(MAX_MESSAGE_TEXT_BYTES);
    if excess > 0 {
        let cut = (excess..=acc.1.len())
            .find(|at| acc.1.is_char_boundary(*at))
            .unwrap_or(acc.1.len());
        acc.1.drain(..cut);
    }
    (acc.1.clone(), switched)
}

impl SessionManager {
    /// Feeds agent events into the session until it exits; returns the exit code and whether it was cancelled.
    pub(super) fn pump_agent_events(
        self: &Arc<Self>,
        id: &str,
        live: &Arc<Live>,
        events: Receiver<AgentEvent>,
    ) -> (Option<i32>, bool) {
        let mut summary_stale = false;
        let mut after_result = false;
        let mut capabilities: Option<Value> = None;
        loop {
            if lock(&live.handle).is_none() {
                return (None, false);
            }
            let received = events.recv_timeout(AGENT_EVENT_WAIT_TIMEOUT);
            let (parent, received) = match received {
                Ok(AgentEvent::Nested {
                    parent_tool_use_id,
                    event,
                }) => (Some(parent_tool_use_id), Ok(*event)),
                other => (None, other),
            };
            let renames_task =
                after_result && matches!(received, Ok(AgentEvent::TasksChanged { .. }));
            after_result = matches!(received, Ok(AgentEvent::ToolResult { .. }));
            let continues_message = !renames_task
                && matches!(
                    received,
                    Ok(AgentEvent::Text { .. }
                        | AgentEvent::Thinking { .. }
                        | AgentEvent::ToolUse { .. }
                        | AgentEvent::Question { .. }
                        | AgentEvent::TasksChanged { .. })
                );
            if summary_stale && !continues_message {
                summary_stale = false;
                self.emit_updated(id);
            }
            match received {
                Ok(AgentEvent::Exited { code, reason }) => {
                    lock(&live.handle).take();
                    return (code, reason == ExitReason::Cancelled);
                }
                Ok(AgentEvent::PermissionRequest {
                    id: request_id,
                    tool,
                    input,
                }) => self.queue_permission_request(id, live, request_id, tool, input),
                Ok(AgentEvent::QuestionRequest {
                    id: request_id,
                    questions,
                }) => self.queue_question_request(id, live, request_id, questions),
                Ok(AgentEvent::Capabilities {
                    slash_commands,
                    skills,
                    mcp_servers,
                    agents,
                }) => {
                    capabilities = Some(json!({
                        "slashCommands": slash_commands,
                        "skills": skills,
                        "mcpServers": mcp_servers,
                        "agents": agents,
                    }));
                }
                Ok(event) => {
                    let started = matches!(event, AgentEvent::SessionStarted { .. });
                    let extra = if started { capabilities.take() } else { None };
                    summary_stale |=
                        self.apply_agent_event(id, live, event, parent.as_deref(), extra);
                    if summary_stale && renames_task {
                        summary_stale = false;
                        self.emit_updated(id);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => self.send_held(id, live),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    lock(&live.handle).take();
                    return (None, false);
                }
            }
        }
    }

    /// Applies one event, nested under tool use `parent` when a sub-agent's, `extra` capabilities merged into a start.
    /// True when the session summary changed and its update is still to be emitted.
    pub(super) fn apply_agent_event(
        self: &Arc<Self>,
        id: &str,
        live: &Arc<Live>,
        event: AgentEvent,
        parent: Option<&str>,
        extra: Option<Value>,
    ) -> bool {
        let ends_message = matches!(
            event,
            AgentEvent::SessionStarted { .. }
                | AgentEvent::Thinking { .. }
                | AgentEvent::ToolUse { .. }
                | AgentEvent::ToolResult { .. }
                | AgentEvent::Question { .. }
        ) && lock(&live.message_text).0.as_deref() == parent;
        if ends_message || matches!(event, AgentEvent::TurnEnded { .. }) {
            lock(&live.message_text).1.clear();
            lock(&live.image_paths).clear();
        }
        match event {
            started @ AgentEvent::SessionStarted { .. } => {
                self.on_session_started(id, live, started, extra)
            }
            AgentEvent::Notice {
                subtype,
                provider_session_id,
                model,
                permission_mode,
                tools,
            } => {
                let event = Self::system_event(
                    &subtype,
                    provider_session_id,
                    model,
                    tools,
                    permission_mode,
                );
                self.push_event(id, live, event);
            }
            AgentEvent::Compacted => {
                self.update(id, |r| record_compaction(&mut r.context, now_ms()));
                self.emit_updated(id);
            }
            AgentEvent::ContextUsage {
                tokens,
                model,
                window,
            } => return self.on_context_usage(id, tokens, model.as_deref(), window),
            AgentEvent::TasksChanged { tasks } => {
                self.update(id, |r| r.tasks = tasks);
                return true;
            }
            AgentEvent::Text { text } => self.on_text(id, live, parent, text),
            event @ (AgentEvent::Thinking { .. } | AgentEvent::ToolUse { .. }) => {
                if let Some(event) = session_event(event) {
                    self.push_event(id, live, nested(event, parent));
                }
            }
            AgentEvent::Question {
                id: tool_id,
                questions,
            } => {
                let question = PendingQuestion {
                    tool_use_id: tool_id,
                    questions,
                    permission_request_id: None,
                    control_request_id: None,
                };
                self.enqueue_question(id, live, question, parent);
            }
            AgentEvent::ToolResult {
                id: tool_use_id,
                output,
                is_error,
            } => self.on_tool_result(id, live, parent, tool_use_id, &output, is_error),
            AgentEvent::BackgroundRunStarted {
                run_id,
                transcript_dir,
            } => {
                let launch = crate::workflow_progress::WorkflowLaunch {
                    run_id,
                    transcript_dir,
                };
                self.on_background_run(id, live, launch);
            }
            ended @ AgentEvent::TurnEnded { .. } => self.on_turn_ended(id, live, ended),
            AgentEvent::RateLimit {
                status,
                is_using_overage,
                five_hour,
                seven_day,
            } => {
                let info = RateLimitInfo {
                    status,
                    is_using_overage,
                    five_hour,
                    seven_day,
                    observed_at: now_ms(),
                };
                self.on_rate_limit_event(id, info);
            }
            AgentEvent::Log { line } => {
                let event = LogSessionEvent {
                    kind: SessionEventKind::Log,
                    text: line,
                };
                self.push_event(id, live, serde_json::to_value(event).unwrap_or(Value::Null));
            }
            AgentEvent::Raw(raw) => self.push_event(
                id,
                live,
                json!({ "kind": SessionEventKind::Raw, "raw": raw }),
            ),
            AgentEvent::PermissionRequest { .. }
            | AgentEvent::Capabilities { .. }
            | AgentEvent::Nested { .. }
            | AgentEvent::QuestionRequest { .. }
            | AgentEvent::Exited { .. } => {}
        }
        false
    }

    /// Records what the started agent announces and logs it, `extra` capabilities merged in.
    fn on_session_started(
        &self,
        id: &str,
        live: &Arc<Live>,
        started: AgentEvent,
        extra: Option<Value>,
    ) {
        let AgentEvent::SessionStarted {
            provider_session_id,
            model,
            permission_mode,
            tools,
        } = started
        else {
            return;
        };
        self.update(id, |r| {
            r.effective_permission_mode = permission_mode.clone()
        });
        if let Some(sid) = &provider_session_id {
            self.update(id, |r| {
                r.provider_session_id = Some(sid.clone());
                r.claude_session_id = Some(sid.clone());
                if r.model.is_none() {
                    r.model = model.clone();
                }
            });
        }
        let mut event = Self::system_event(
            TurnSubtype::Init.as_str(),
            provider_session_id,
            model,
            tools,
            permission_mode,
        );
        if let (Some(Value::Object(extra)), Value::Object(map)) = (extra, &mut event) {
            map.extend(extra);
        }
        self.push_event(id, live, event);
    }

    /// Stores the context use of the session; true when it changed.
    fn on_context_usage(
        &self,
        id: &str,
        tokens: u64,
        model: Option<&str>,
        window: Option<u64>,
    ) -> bool {
        self.update(id, |r| {
            let next = context_usage(
                tokens,
                model.or(r.model.as_deref()),
                window,
                r.context.as_ref(),
            );
            let changed = r.context.as_ref() != Some(&next);
            r.context = Some(next);
            changed
        })
        .unwrap_or(false)
    }

    /// Logs a text delta, keeps the message it belongs to and emits the images that message cites.
    fn on_text(&self, id: &str, live: &Arc<Live>, parent: Option<&str>, text: String) {
        if text.is_empty() {
            return;
        }
        if let Some(event) = session_event(AgentEvent::Text { text: text.clone() }) {
            self.push_event(id, live, nested(event, parent));
        }
        let (message, reset_images) = accumulate_message(live, parent, &text);
        if reset_images {
            lock(&live.image_paths).clear();
        }
        if parent.is_none() {
            if let Some(r) = lock(&self.index).get_mut(id) {
                Arc::make_mut(r).last_text =
                    Some(aidp_util::text::tail(&message, LAST_TEXT_MAX_CHARS).to_string());
            }
        }
        self.push_images(id, live, parent, None, &[], &message);
    }

    /// Logs a tool result, emits its images and follows the run it started.
    fn on_tool_result(
        &self,
        id: &str,
        live: &Arc<Live>,
        parent: Option<&str>,
        tool_use_id: String,
        output: &Value,
        is_error: bool,
    ) {
        let (output, inline) = split_images(output);
        let content = aidp_agents::output_text::output_text(&output);
        let result = AgentEvent::ToolResult {
            id: tool_use_id.clone(),
            output,
            is_error,
        };
        if let Some(event) = session_event(result) {
            self.push_event(id, live, nested(event, parent));
        }
        self.push_images(id, live, parent, Some(&tool_use_id), &inline, &content);
        if let Some(run_id) = crate::workflow_progress::parse_run_start_run_id(&content) {
            self.capture_run_id(id, run_id);
        }
    }

    /// Watches a background workflow run the first time it is announced.
    fn on_background_run(
        self: &Arc<Self>,
        id: &str,
        live: &Arc<Live>,
        launch: crate::workflow_progress::WorkflowLaunch,
    ) {
        let is_new_run = lock(&live.workflow_runs).insert(launch.run_id.clone());
        if is_new_run {
            self.start_workflow_watcher(id, live, launch);
        }
    }

    /// Settles a finished turn: its figures, the session state, whether input closes, held messages.
    fn on_turn_ended(&self, id: &str, live: &Arc<Live>, ended: AgentEvent) {
        let AgentEvent::TurnEnded {
            is_error,
            subtype,
            result,
            ..
        } = &ended
        else {
            return;
        };
        let is_error = *is_error;
        live.last_turn_error.store(is_error, Ordering::SeqCst);
        *lock(&live.provider_error) =
            is_error.then(|| format!("{} {result}", subtype.as_deref().unwrap_or_default()));
        let holding = !lock(&live.held).is_empty();
        {
            let mut queue = lock(&live.question_queue);
            queue.asked_this_turn = false;
            queue
                .waiting
                .retain(|(question, _)| question.control_request_id.is_none());
        }
        let (auto_close, relaunched) = self.count_turn(id, &ended, holding);
        if relaunched && !is_error {
            let _ = self.transition_best_effort(id, SessionEvent::TurnCompleted, |_| {});
        }
        let mut handed_back = false;
        if !auto_close {
            let _ = self.transition_best_effort(id, SessionEvent::TurnEnded, |record| {
                handed_back = record.auto_close
            });
        }
        if let Some(mut turn_end) = session_event(ended) {
            if holding {
                turn_end["continues"] = json!(true);
            }
            self.push_event(id, live, turn_end);
        }
        self.publish_turn_end(id, is_error);
        let closes_now = if auto_close {
            self.snapshot(id).is_none_or(|record| record.auto_close)
        } else {
            handed_back && !holding
        };
        if closes_now {
            Self::close_input(live);
        } else if auto_close {
            let _ = self.transition_best_effort(id, SessionEvent::TurnEnded, |_| {});
        }
        self.send_held(id, live);
    }

    /// Adds the turn `ended` to the record; whether the session auto-closes and was relaunched.
    fn count_turn(&self, id: &str, ended: &AgentEvent, holding: bool) -> (bool, bool) {
        let AgentEvent::TurnEnded {
            is_error,
            subtype,
            result,
            cost_usd,
            usage,
            ..
        } = ended
        else {
            return (false, false);
        };
        let provider = self.session_provider(id);
        self.update(id, |r| {
            r.turns += 1;
            if let Some(u) = usage {
                let acc = r.usage.get_or_insert_with(TokenTotals::default);
                acc.add(&TokenTotals::from(*u));
            }
            let reported = cost_usd.map(|c| r.cost_base_usd.unwrap_or(0.0) + c);
            let priced = match (&provider, &r.usage) {
                (Some(provider), Some(total)) => {
                    provider.cost_usd(r.model.as_deref(), &total.to_agent(), reported)
                }
                _ => reported,
            };
            if priced.is_some() {
                r.cost_usd = priced;
            }
            if !result.is_empty() {
                let tail = aidp_util::text::tail(result, LAST_TEXT_MAX_CHARS);
                r.last_text = Some(tail.to_string());
            } else if *is_error {
                if let Some(s) = subtype {
                    r.last_text = Some(format!("[{s}]"));
                }
            }
            (
                r.auto_close && r.pending_question.is_none() && !holding,
                r.resumed,
            )
        })
        .unwrap_or_default()
    }

    /// Publishes the turn figures, then counts the changed files off the event thread.
    fn publish_turn_end(&self, id: &str, is_error: bool) {
        let Some(rec) = self.snapshot(id) else {
            return;
        };
        let mut d = Self::summary(&rec);
        d["isError"] = json!(is_error);
        d["costUsd"] = json!(rec.cost_usd);
        d["usage"] = json!(rec.usage);
        self.bus.emit(EVENT_TURN_END, d);

        let (bus, sid, cwd) = (self.bus.clone(), rec.id.clone(), rec.cwd);
        std::thread::spawn(move || {
            let count = crate::changes::changed_count(Path::new(&cwd));
            bus.emit(
                EVENT_CHANGES,
                json!({ "sessionId": sid, "fileCount": count }),
            );
        });
    }

    /// Keeps the rate limit the agent reports, for its provider and for the shared subscription.
    fn on_rate_limit_event(&self, id: &str, info: RateLimitInfo) {
        let provider = self.snapshot(id).and_then(|record| record.provider);
        let isolated = provider
            .as_deref()
            .is_some_and(|name| self.provider_is_isolated_subscription(name));
        if let Some(provider) = provider {
            self.note_provider_rate_limit(&provider, &info);
        }
        if !isolated {
            self.on_rate_limit(info);
        }
    }

    /// The folder holding the images session `id` received inline.
    pub fn images_dir(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.images"))
    }

    /// The folder holding the files attached to session `id`.
    pub fn uploads_dir(&self, id: &str) -> PathBuf {
        self.dir.join(format!(
            "{id}.{}",
            aidp_gateway_base::models::constants::session_elements::UPLOADS_SUFFIX
        ))
    }

    /// Deletes the images and uploaded files of session `id`.
    pub(super) fn remove_attachments(&self, id: &str) {
        let _ = std::fs::remove_dir_all(self.images_dir(id));
        let _ = std::fs::remove_dir_all(self.uploads_dir(id));
    }

    /// [`Self::remove_attachments`] and the MCP choice, for a session that leaves no record.
    pub(super) fn remove_session_files(&self, id: &str) {
        self.remove_attachments(id);
        if let Err(error) = self.mcp_hub.forget(id) {
            tracing::warn!(session = %id, "cannot drop the MCP choice: {error:#}");
        }
    }

    /// Emits one `image` event per inline image and per existing image file `text` cites.
    pub(super) fn push_images(
        &self,
        id: &str,
        live: &Live,
        parent: Option<&str>,
        tool_use_id: Option<&str>,
        inline: &[AgentImage],
        text: &str,
    ) {
        if inline.is_empty() && crate::session_images::extract_image_refs(text).is_empty() {
            return;
        }
        let project_paths: Vec<PathBuf> = self
            .projects
            .list()
            .iter()
            .map(|project| PathBuf::from(&project.path))
            .collect();
        let vault = self.configured_vault().ok().flatten();
        let allowed = crate::workspace_resolver::image_base_roots(
            &project_paths,
            vault.as_ref().map(|vault| vault.root.as_path()),
        );
        let cwd = self
            .snapshot(id)
            .map(|record| record.cwd)
            .unwrap_or_default();
        let roots = crate::session_images::image_roots(&allowed, self.images_dir(id), &cwd);
        let mut local_seen = HashSet::new();
        let events = {
            let mut streamed =
                (tool_use_id.is_none() && inline.is_empty()).then(|| lock(&live.image_paths));
            let seen = streamed.as_deref_mut().unwrap_or(&mut local_seen);
            crate::session_images::image_events(
                &self.images_dir(id),
                tool_use_id,
                inline,
                text,
                &roots,
                seen,
            )
        };
        for mut event in events {
            if let Some(parent) = parent {
                event["parentToolUseId"] = json!(parent);
            }
            self.push_event(id, live, event);
        }
    }

    /// Attaches a question raised as a request to the question still waiting for one, else asks it.
    pub(super) fn queue_question_request(
        self: &Arc<Self>,
        id: &str,
        live: &Arc<Live>,
        request_id: String,
        questions: Value,
    ) {
        let unattached = |question: &PendingQuestion| {
            question.control_request_id.is_none() && question.permission_request_id.is_none()
        };
        let attachable = self
            .snapshot(id)
            .is_some_and(|record| record.pending_question.as_ref().is_some_and(unattached));
        if attachable {
            self.update(id, |record| {
                if let Some(question) = record
                    .pending_question
                    .as_mut()
                    .filter(|question| unattached(question))
                {
                    question.control_request_id = Some(request_id.clone());
                }
            });
            return;
        }
        if let Some((question, _)) = lock(&live.question_queue)
            .waiting
            .iter_mut()
            .find(|(question, _)| unattached(question))
        {
            question.control_request_id = Some(request_id);
            return;
        }
        let question = PendingQuestion {
            tool_use_id: request_id.clone(),
            questions,
            permission_request_id: None,
            control_request_id: Some(request_id),
        };
        self.enqueue_question(id, live, question, None);
    }

    /// Asks `question`, or keeps it until the one the user is answering is done.
    fn enqueue_question(
        &self,
        id: &str,
        live: &Live,
        question: PendingQuestion,
        parent: Option<&str>,
    ) {
        let open = self.snapshot(id).and_then(|record| record.pending_question);
        {
            let mut queue = lock(&live.question_queue);
            let waits = open
                .is_some_and(|open| open.permission_request_id.is_some() || queue.asked_this_turn);
            if waits {
                queue
                    .waiting
                    .push_back((question, parent.map(str::to_string)));
                return;
            }
        }
        self.present_question(id, live, question, parent);
    }

    /// Shows `question` to the user; a refused one is answered with no choice so the agent goes on.
    fn present_question(
        &self,
        id: &str,
        live: &Live,
        question: PendingQuestion,
        parent: Option<&str>,
    ) {
        let tool_use_id = question.tool_use_id.clone();
        let questions = question.questions.clone();
        let request_id = question.control_request_id.clone();
        if !self.ask_question(id, question) {
            if let (Some(request_id), Some(handle)) = (request_id, Self::agent(live)) {
                if let Err(error) = handle.answer_question(&request_id, &[]) {
                    warn!(target: SESSIONS_LOG_TARGET, session = %id, %error, "cannot skip a refused question");
                }
            }
            return;
        }
        lock(&live.question_queue).asked_this_turn = true;
        self.publish_question(id, live, &tool_use_id, &questions, parent);
    }

    /// Records the asked question in the session's events and announces it on the bus.
    fn publish_question(
        &self,
        id: &str,
        live: &Live,
        tool_use_id: &str,
        questions: &Value,
        parent: Option<&str>,
    ) {
        let mut event = question_event(tool_use_id, questions);
        if let Some(parent) = parent {
            event["parentToolUseId"] = json!(parent);
        }
        self.push_event(id, live, event);
        if let Some(record) = self.snapshot(id) {
            let texts: Vec<Value> = questions
                .as_array()
                .map(|all| all.iter().map(|q| QuestionText::of(q).question).collect())
                .unwrap_or_default();
            let mut summary = Self::summary(&record);
            summary["questions"] = json!(texts);
            self.bus.emit(SESSION_QUESTION_EVENT, summary);
        }
    }

    pub(super) fn queue_permission_request(
        self: &Arc<Self>,
        id: &str,
        live: &Arc<Live>,
        request_id: String,
        tool: String,
        input: Value,
    ) {
        lock(&live.permission_requests).push_back(
            crate::models::hosted_permission_request::HostedPermissionRequest {
                id: request_id,
                tool,
                input,
            },
        );
        self.show_hosted_permission(id, live);
    }

    /// The provider running session `id`; claude for a record that names none.
    pub(super) fn session_provider(&self, id: &str) -> Option<Arc<dyn AgentProvider>> {
        let provider_id = self
            .snapshot(id)
            .and_then(|record| record.provider)
            .unwrap_or_else(|| LEGACY_PROVIDER.to_string());
        lock(&self.providers).get(&provider_id).cloned()
    }

    /// The name of the provider running session `id`, as its hosted prompts word it.
    pub(super) fn provider_label(&self, id: &str) -> String {
        let provider_id = self
            .snapshot(id)
            .and_then(|record| record.provider)
            .unwrap_or_else(|| LEGACY_PROVIDER.to_string());
        lock(&self.providers)
            .get(&provider_id)
            .map_or(provider_id, |provider| provider.display_name())
    }

    pub(super) fn show_hosted_permission(&self, id: &str, live: &Arc<Live>) {
        use crate::models::hosted_permission_wording::HostedPermissionWording;
        if self
            .snapshot(id)
            .is_some_and(|record| record.pending_question.is_none())
        {
            let next = lock(&live.question_queue).waiting.pop_front();
            if let Some((question, parent)) = next {
                self.present_question(id, live, question, parent.as_deref());
                return;
            }
        }
        let wording = HostedPermissionWording::new(self.provider_label(id));
        let mut requests = lock(&live.permission_requests);
        let Some(request) = requests.front().cloned() else {
            return;
        };
        if self
            .snapshot(id)
            .is_some_and(|record| record.pending_question.is_some())
        {
            return;
        }
        let description = format!("{}\n{}", request.tool, request.input);
        let questions =
            serde_json::to_value(vec![crate::models::provider_question::ProviderQuestion {
                question: wording.question(),
                header: wording.header(),
                options: vec![
                    crate::models::provider_question_option::ProviderQuestionOption {
                        label: hosted_permission::DENY.to_string(),
                        description: description.clone(),
                    },
                    crate::models::provider_question_option::ProviderQuestionOption {
                        label: hosted_permission::ALLOW.to_string(),
                        description,
                    },
                ],
            }])
            .unwrap_or(Value::Null);
        let asked = self.ask_question(
            id,
            PendingQuestion {
                tool_use_id: request.id.clone(),
                questions: questions.clone(),
                permission_request_id: Some(request.id.clone()),
                control_request_id: None,
            },
        );
        if !asked {
            let denied =
                Self::agent(live).map(|handle| handle.reply_permission(&request.id, false));
            drop(denied);
            requests.pop_front();
            return;
        }
        self.publish_question(id, live, &request.id, &questions, None);
    }

    pub(super) fn system_event(
        subtype: &str,
        provider_session_id: Option<String>,
        model: Option<String>,
        tools: Value,
        permission_mode: Option<String>,
    ) -> Value {
        let mut event = json!({
            "kind": SessionEventKind::System,
            "subtype": subtype,
            "sessionId": provider_session_id,
            "model": model,
            "tools": tools,
        });
        if let Some(mode) = permission_mode {
            event["permissionMode"] = json!(mode);
        }
        event
    }

    /// Tail a launched `Workflow` run's journal on its own thread, publishing bus and JSONL events.
    /// Stops when `live.workflow_stop` is set at session end.
    pub(super) fn start_workflow_watcher(
        self: &Arc<Self>,
        id: &str,
        live: &Arc<Live>,
        launch: crate::workflow_progress::WorkflowLaunch,
    ) {
        let (mgr, live2, session_id, bus, stop) = (
            self.clone(),
            live.clone(),
            id.to_string(),
            self.bus.clone(),
            live.workflow_stop.clone(),
        );
        crate::workflow_progress::watch(launch, stop, move |mut payload| {
            if let Value::Object(map) = &mut payload {
                map.insert("sessionId".to_string(), json!(session_id));
            }
            mgr.push_event(
                &session_id,
                &live2,
                json!({
                    "kind": SessionEventKind::WorkflowProgress,
                    "runId": payload["runId"],
                    "phase": payload["phase"],
                    "label": payload["label"],
                    "agent": payload["agent"],
                    "status": payload["status"],
                }),
            );
            bus.emit(EVENT_WORKFLOW_PROGRESS, payload);
        });
    }

    /// Store the session's run id from the first `aidp run start` envelope; later ones are ignored.
    /// The capture is logged with the session id and the ticket key of its origin.
    pub(super) fn capture_run_id(&self, id: &str, run_id: String) {
        let mut ticket_key: Option<String> = None;
        let captured = self
            .update(id, |record| {
                if record.workflow_run_id.is_some() {
                    return false;
                }
                record.workflow_run_id = Some(run_id.clone());
                ticket_key = record.origin.r#ref.clone();
                true
            })
            .unwrap_or(false);
        if captured {
            info!(target: SESSIONS_LOG_TARGET,
                session_id = %id,
                run_id = %run_id,
                ticket_key = ticket_key.as_deref().unwrap_or_default(),
                "session run id captured"
            );
        }
    }

    /// Stores `question` and moves the session to waiting for the user; `false` when the machine refuses.
    pub(super) fn ask_question(&self, id: &str, question: PendingQuestion) -> bool {
        let stored = self.transition_best_effort(id, SessionEvent::QuestionAsked, |record| {
            record.pending_question = Some(question)
        });
        matches!(stored, Some(Ok(_)))
    }

    /// Restores a cleared question after a failed reply, unless a newer question arrived meanwhile.
    pub(super) fn restore_question_if_empty(&self, id: &str, question: PendingQuestion) {
        if self
            .snapshot(id)
            .is_some_and(|record| record.pending_question.is_none())
        {
            self.ask_question(id, question);
        }
    }

    /// Clears the pending question and moves back to running; a refused move still clears the field.
    pub(super) fn clear_question(&self, id: &str) {
        let clear = |record: &mut SessionRecord| record.pending_question = None;
        if !matches!(
            self.transition_best_effort(id, SessionEvent::QuestionAnswered, clear),
            Some(Ok(_))
        ) {
            self.update(id, clear);
        }
    }

    pub(super) fn push_event(&self, id: &str, live: &Live, mut ev: Value) {
        ev["ts"] = json!(now_ms());
        let line = ev.to_string();
        lock(&live.events).push(ev.clone(), line.len());
        let subagents_changed =
            crate::session_activity::track_open_subagent(&mut lock(&live.open_subagents), &ev);
        let flush_now = ev["kind"].as_str().is_some_and(|kind| {
            [
                SessionEventKind::TurnEnd,
                SessionEventKind::Question,
                SessionEventKind::Error,
            ]
            .iter()
            .any(|flushing| flushing.as_str() == kind)
        });
        lock(&live.log).append_line(line, flush_now);
        let is_activity = ev["kind"].as_str().is_some_and(|kind| {
            ACTIVITY_KINDS
                .iter()
                .any(|activity| activity.as_str() == kind)
        });
        if let Some(r) = lock(&self.index).get_mut(id) {
            let record = Arc::make_mut(r);
            record.event_count += 1;
            if is_activity {
                record.last_activity_at = Some(now_iso());
            }
        }
        if subagents_changed {
            self.emit_updated(id);
        }
    }

    /// Writes the buffered events of live session `id` to its file, so a reader of the file sees them all.
    pub(super) fn flush_events(&self, id: &str) {
        let live = lock(&self.live).get(id).cloned();
        if let Some(live) = live {
            lock(&live.log).flush();
        }
    }

    /// Writes and releases the event file handle of live session `id`, before the file is deleted.
    pub(super) fn close_events(&self, id: &str) {
        let live = lock(&self.live).get(id).cloned();
        if let Some(live) = live {
            lock(&live.log).close();
        }
    }

    pub(super) fn events_file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}{EVENTS_FILE_SUFFIX}"))
    }

    pub(super) fn emit_updated(&self, id: &str) {
        if let Some(rec) = self.snapshot(id) {
            self.bus.emit(EVENT_UPDATED, Self::summary(&rec));
        }
    }
}

/// The answers of the reply to `questions`, in question order; a question can be keyed by its text or its index.
pub(super) fn agent_answers(questions: &Value, replies: &Value) -> Vec<AgentAnswer> {
    let empty = Vec::new();
    questions
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .enumerate()
        .filter_map(|(index, question)| {
            let asked = QuestionText::of(question);
            let text = asked.question.as_str().unwrap_or("");
            let reply = ReplyAnswer::of(
                replies
                    .get(text)
                    .or_else(|| replies.get(index.to_string()))?,
            );
            let labels = match &reply.answer {
                Value::Array(labels) => labels
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect(),
                other => vec![other.as_str().unwrap_or_default().to_string()],
            };
            Some(AgentAnswer {
                index,
                question: text.to_string(),
                labels,
                note: reply.note.as_str().map(str::to_string),
            })
        })
        .collect()
}
