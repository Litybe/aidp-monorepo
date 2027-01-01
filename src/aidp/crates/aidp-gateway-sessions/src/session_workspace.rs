//! The workspace side of the session manager: holds, lanes, scratch checkouts and launch workspace resolution.

use super::*;
use crate::models::ensure_request::EnsureRequest;
use aidp_gateway_base::models::enums::origin_kind::OriginKind;
use aidp_gateway_base::models::origin::Origin;
use aidp_gateway_base::models::start_request::StartRequest;
use aidp_gateway_base::models::worktree_refused::WorktreeRefused;

impl SessionManager {
    /// Every workspace key with a live session; collects live ids first, then locks the index.
    /// This keeps `finish`'s index-then-live lock order.
    pub(super) fn running_workspace_keys(&self) -> Vec<String> {
        let live_ids: Vec<String> = lock(&self.live).keys().cloned().collect();
        let mut keys: Vec<String> = {
            let idx = lock(&self.index);
            live_ids
                .into_iter()
                .filter_map(|id| idx.get(&id).map(|rec| workspace_key_of(rec)))
                .collect()
        };
        keys.extend(lock(&self.held_workspaces).keys().cloned());
        keys
    }

    /// True while a session runs in, or a writer holds, the workspace `workspace_key`.
    pub fn is_workspace_busy(&self, workspace_key: &str) -> bool {
        self.running_workspace_keys()
            .iter()
            .any(|key| key == workspace_key)
    }

    /// Reserves a workspace for a writer that is not a session.
    /// Returns false when a session runs there or another writer holds it.
    pub fn try_hold_workspace(&self, workspace_key: &str) -> bool {
        self.hold_workspace_as(workspace_key, None)
    }

    /// Like [`Self::try_hold_workspace`], recording the stage so a conflict can name it.
    pub fn try_hold_workspace_for_stage(&self, workspace_key: &str, stage: &str) -> bool {
        self.hold_workspace_as(workspace_key, Some(stage.to_string()))
    }

    pub(super) fn hold_workspace_as(&self, workspace_key: &str, stage: Option<String>) -> bool {
        let _gate = lock(&self.admission);
        if self.is_workspace_busy(workspace_key) {
            return false;
        }
        lock(&self.held_workspaces).insert(workspace_key.to_string(), stage);
        true
    }

    /// Frees a workspace taken by [`Self::try_hold_workspace`] and replays a launch queued behind it.
    pub fn release_workspace(self: &Arc<Self>, workspace_key: &str) {
        lock(&self.held_workspaces).remove(workspace_key);
        self.dequeue_next(workspace_key, "");
    }

    /// Writer lanes and plan-lane keys of the live sessions; writers include held workspaces.
    pub(super) fn running_lane_keys(&self) -> (Vec<WriterLane>, Vec<String>) {
        let live_ids: Vec<String> = lock(&self.live).keys().cloned().collect();
        let (mut writers, mut readers) = (Vec::new(), Vec::new());
        {
            let idx = lock(&self.index);
            let groups = lock(&self.session_writer_groups);
            for record in live_ids.iter().filter_map(|id| idx.get(id)) {
                let key = workspace_key_of(record);
                if PermissionMode::Plan.is_named(&record.permission_mode) {
                    readers.push(key);
                } else {
                    writers.push((key, groups.get(&record.id).cloned()));
                }
            }
        }
        writers.extend(
            lock(&self.held_workspaces)
                .keys()
                .map(|key| (key.clone(), None)),
        );
        (writers, readers)
    }

    /// True when the session is no longer live and no other unarchived session shares its workspace.
    pub(super) fn scratch_is_unused(&self, record: &SessionRecord) -> bool {
        if lock(&self.live).contains_key(&record.id) {
            return false;
        }
        let key = workspace_key_of(record);
        crate::session_db::workspace_in_use(&self.database, &key, &record.id)
            .map_err(|error| tracing::warn!(session_id = %record.id, %error, "scratch kept"))
            .is_ok_and(|used| !used)
    }

    /// Removes the session worktree (scratch or managed `.aidp/worktrees/*`) when clean and pushed.
    /// Refuses and publishes `worktree.remove_failed` when local changes or unpushed commits exist.
    pub(super) fn release_session_workspace(&self, record: &SessionRecord) -> Result<(), String> {
        let Some(workspace) = record.workspace.as_ref() else {
            return Ok(());
        };
        let Some(project) = self.projects.get(&record.project_id) else {
            return Ok(());
        };
        let project_path = Path::new(&project.path);
        let merged_oid = |branch: &str| crate::changes::merged_pr_oid(project_path, branch);
        let result = match workspace.kind {
            WorkspaceKind::Scratch => worktrees::release_scratch(
                self.runner.as_ref(),
                &thread::sleep,
                project_path,
                workspace,
                &self.workspace_dirs(),
                &merged_oid,
            ),
            WorkspaceKind::Path => worktrees::release_branch_worktree(
                self.runner.as_ref(),
                &thread::sleep,
                project_path,
                &workspace.path,
                workspace.branch.as_deref(),
                &self.workspace_dirs(),
                &merged_oid,
            )
            .map(|_| ()),
            WorkspaceKind::Project | WorkspaceKind::Ticket | WorkspaceKind::PrWorktree => Ok(()),
        };
        if let Err(error) = result {
            let message = error.to_string();
            warn!(target: SESSIONS_LOG_TARGET, session = %record.id, %error, "cannot release session workspace");
            self.bus.emit(
                WORKTREE_REMOVE_FAILED_EVENT,
                json!(
                    crate::models::worktree_remove_failed::WorktreeRemoveFailed {
                        attempts: 1,
                        error: &message,
                        key: &record.id,
                        path: &workspace.path,
                    }
                ),
            );
            return Err(message);
        }
        Ok(())
    }

    /// Names what occupies `workspace_key`: a live session, else a held writer; `None` when free.
    pub fn workspace_holder(&self, workspace_key: &str) -> Option<String> {
        let live_ids: Vec<String> = lock(&self.live).keys().cloned().collect();
        let session = {
            let idx = lock(&self.index);
            live_ids.into_iter().find(|id| {
                idx.get(id)
                    .is_some_and(|rec| workspace_key_of(rec) == workspace_key)
            })
        };
        match session {
            Some(id) => Some(format!("{HOLDER_SESSION_PREFIX}{id}")),
            None => lock(&self.held_workspaces)
                .get(workspace_key)
                .map(|stage| match stage {
                    Some(name) => format!("{HOLDER_WORKFLOW_STAGE} {name}"),
                    None => HOLDER_WORKFLOW_STAGE.to_string(),
                }),
        }
    }

    /// Resolves an explicit workspace request; runs before the admission lock.
    pub(super) fn resolve_requested_workspace(
        &self,
        requested: &WorkspaceRequest,
        project: &crate::projects::Project,
    ) -> anyhow::Result<ResolvedWorkspace> {
        let project_path = PathBuf::from(&project.path);
        let project_ref = ProjectRef {
            id: project.id.clone(),
            repo: aidp_core::vault::repo_segment(&project_path),
            path: project_path,
        };
        let vault = self.configured_vault()?;
        let workspace = crate::workspace_resolver::resolve_workspace(
            self.runner.as_ref(),
            requested,
            &project_ref,
            vault.as_ref().map(|resolved| resolved.root.as_path()),
        )
        .map_err(|error| anyhow::Error::new(ApiRefusal::from(error)))?;
        Ok(ResolvedWorkspace {
            workspace,
            warnings: Vec::new(),
        })
    }

    /// The workspace a launch runs in: the checkout, or a ticket worktree.
    ///
    /// Never called under the admission lock because it performs git I/O.
    pub(super) fn resolve_workspace(
        &self,
        req: &StartRequest,
        origin: &Origin,
        project: &crate::projects::Project,
    ) -> anyhow::Result<ResolvedWorkspace> {
        if let Some(requested) = &req.workspace {
            return self.resolve_requested_workspace(requested, project);
        }
        if let Some(test) = flow_test_checkout(req, origin, project) {
            return Ok(ResolvedWorkspace {
                workspace: project_workspace(&test),
                warnings: Vec::new(),
            });
        }
        let checkout = project_workspace(&project.path);
        let unchanged = |warnings: Vec<String>| ResolvedWorkspace {
            workspace: checkout.clone(),
            warnings,
        };
        if origin.is(OriginKind::Ui) {
            return Ok(unchanged(Vec::new()));
        }
        let requested = req
            .worktree
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty());
        let ci_feature = (origin.is(OriginKind::Ci))
            .then(|| req.inputs.as_ref()?.get(INPUT_FEATURE).cloned())
            .flatten();
        let Some(vault) = self.configured_vault()? else {
            let warnings = requested
                .map(|_| vec![WARNING_WORKTREE_NO_VAULT.to_string()])
                .unwrap_or_default();
            return Ok(unchanged(warnings));
        };
        let project_path = Path::new(&project.path);
        let repo = aidp_core::vault::repo_segment(project_path);
        if let Some(key) = requested {
            let copy = aidp_tickets::config::load(&vault.root)
                .dispatcher
                .worktree_copy;
            let base = aidp_tickets::store::TicketStore::open(&vault.root)
                .ok()
                .and_then(|store| worktrees::ticket_base(&store, key));
            let request = EnsureRequest {
                project: project_path,
                vault: &vault.root,
                repo: &repo,
                key,
                copy: &copy,
                base: base.as_deref(),
            };
            let ensured = worktrees::ensure_based(self.runner.as_ref(), &request).map_err(
                |error| match error {
                    worktrees::EnsureError::BranchCheckedOutElsewhere { .. } => {
                        anyhow::Error::new(WorktreeRefused {
                            slug: error.slug(),
                            detail: error.to_string(),
                        })
                    }
                    other => anyhow!(other),
                },
            )?;
            self.bus.emit(
                EVENT_WORKTREE_CREATED,
                json!({
                    "key": key,
                    "project": project.id,
                    "path": ensured.workspace.path,
                    "branch": ensured.workspace.branch,
                    "reused": ensured.reused,
                }),
            );
            return Ok(ResolvedWorkspace {
                workspace: ensured.workspace,
                warnings: Vec::new(),
            });
        }
        let existing = ci_feature.and_then(|feature| {
            worktrees::existing_for_branch(
                self.runner.as_ref(),
                project_path,
                &vault.root,
                &repo,
                &worktrees::branch_for(&feature),
            )
        });
        Ok(match existing {
            Some(workspace) => ResolvedWorkspace {
                workspace,
                warnings: Vec::new(),
            },
            None => unchanged(Vec::new()),
        })
    }

    /// The directory a native run of `req` works in, prepared like a session's
    /// (ticket worktree, requested workspace); `None` keeps the project checkout.
    pub fn native_workspace(&self, req: &StartRequest) -> anyhow::Result<Option<PathBuf>> {
        let Some(project) = self.projects.get(&req.project_id) else {
            return Ok(None);
        };
        let origin = req
            .origin
            .clone()
            .unwrap_or_else(|| Origin::new(OriginKind::Api.as_str()));
        let resolved = self.resolve_workspace(req, &origin, &project)?;
        let checkout = project_workspace(&project.path).path;
        Ok((resolved.workspace.path != checkout).then_some(resolved.workspace.path))
    }
}

/// The test checkout a flow pipeline step works in: a step of a `workspace: project` flow (origin
/// `flow`, no ticket worktree, no explicit workspace) of a project that has one.
pub(super) fn flow_test_checkout(
    req: &StartRequest,
    origin: &Origin,
    project: &crate::projects::Project,
) -> Option<String> {
    (origin.is(OriginKind::Flow) && req.worktree.is_none() && req.workspace.is_none())
        .then(|| project.test_checkout.clone())
        .flatten()
}

/// The admission key of a record: its workspace, else the checkout at its cwd.
pub(crate) fn workspace_key_of(record: &SessionRecord) -> String {
    match &record.workspace {
        Some(workspace) => workspace.key(),
        None => project_workspace(&record.cwd).key(),
    }
}

/// Where a launch runs and what to report about that choice.
pub(super) struct ResolvedWorkspace {
    pub(super) workspace: Workspace,
    pub(super) warnings: Vec<String>,
}
