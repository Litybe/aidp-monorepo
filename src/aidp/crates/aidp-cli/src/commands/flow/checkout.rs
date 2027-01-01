//! `flow git-checkout` and `flow git-restore`: a flow with `workspace: project` works in the main
//! checkout of the project. The first puts it on the branch of the ticket (created from the base
//! branch when absent), the second gives it back to the base branch.

use super::{
    branch_of, flow_ticket, foreign_authors, git_output, git_stdout, git_succeeds, issue_type_of,
    typed, verify_args, CommandOutput, Ctx, GIT_FAILED_MESSAGE,
};
use crate::models::checkout_outcome::CheckoutOutcome;
use crate::models::constants::flow_git::*;
use crate::models::enums::checkout_reason::CheckoutReason;
use crate::models::restore_outcome::RestoreOutcome;
use aidp_core::models::constants::git::{self, LOCAL_REF_PREFIX, ORIGIN_REMOTE};
use aidp_core::ExitStatus;
use aidp_gateway::native_runs::scope_guard::{is_unity_editor_owned, is_unity_project};
use aidp_unity::models::constants::diff::META_SUFFIX;
use aidp_unity::models::constants::project::UNITY_PROJECT_MARKER;
use aidp_util::paths::path_key;
use serde_json::Value;
use std::path::Path;

const GIT_NUL_SEPARATED: &str = "-z";
/// Porcelain code of a tracked file modified in the work tree and not staged.
const WORKTREE_MODIFIED_CODE: &str = " M";
const UNTRACKED_CODE: &str = "??";
const OVERWRITTEN_HEADER: &str = "untracked working tree files would be overwritten";
const GIT_SHOW_CURRENT: [&str; 2] = ["branch", "--show-current"];
const GIT_ORIGIN_HEAD: [&str; 3] = [
    git::SYMBOLIC_REF,
    git::SHORT_FLAG,
    git::ORIGIN_HEAD_FULL_REF,
];
const BASE_CANDIDATES: [&str; 2] = ["main", "master"];
const NO_SKIP_WORKTREE: &str = "--no-skip-worktree";
const FILES_SHOWN: usize = 20;
const GIT_RESET: &str = "reset";

/// The branch of the ticket: `fix/` for a bug, `feat/` otherwise, followed by the ticket key.
pub(super) fn ticket_branch(ctx: &Ctx, key: &str) -> anyhow::Result<String> {
    let ticket_key = flow_ticket(ctx, key)
        .as_ref()
        .and_then(|ticket| ticket.get(aidp_gateway::models::constants::flow_execution::TICKET_KEY))
        .and_then(Value::as_str)
        .unwrap_or(key)
        .to_string();
    Ok(branch_of(&ticket_key, issue_type_of(ctx, key)?))
}

/// The base branch: the remote's default branch, else `main`, else `master`.
pub(super) fn base_branch(ctx: &Ctx, workspace: &Path) -> anyhow::Result<String> {
    if let Ok(head) = git_stdout(ctx, workspace, &GIT_ORIGIN_HEAD) {
        if let Some(name) = head.trim().strip_prefix("origin/") {
            return Ok(name.to_string());
        }
    }
    for candidate in BASE_CANDIDATES {
        let local = format!("{LOCAL_REF_PREFIX}{candidate}");
        if git_succeeds(ctx, workspace, &verify_args(&local))? {
            return Ok(candidate.to_string());
        }
    }
    Err(typed(
        ExitStatus::NotFound,
        "no base branch found (origin/HEAD, main or master)",
    ))
}

fn current_branch(ctx: &Ctx, workspace: &Path) -> anyhow::Result<String> {
    Ok(git_stdout(ctx, workspace, &GIT_SHOW_CURRENT)?
        .trim()
        .to_string())
}

/// The paths `git status` lists (untracked included), minus the Unity editor's own noise.
fn dirty_files(ctx: &Ctx, workspace: &Path) -> anyhow::Result<Vec<String>> {
    let raw = git_stdout(
        ctx,
        workspace,
        &[
            git::STATUS,
            git::PORCELAIN_FLAG,
            GIT_NUL_SEPARATED,
            git::UNTRACKED_ALL_FLAG,
        ],
    )?;
    let unity = is_unity_project(workspace);
    Ok(aidp_core::git::parse_porcelain_z(&raw)
        .into_iter()
        .map(|entry| (entry.code, entry.path))
        .filter(|(code, path)| !(unity && is_editor_noise(code, path)))
        .filter(|(code, path)| !is_line_ending_only(ctx, workspace, code, path))
        .map(|(code, path)| format!("{code} {path}"))
        .collect())
}

/// True for a tracked file modified in the work tree only, whose diff vanishes once a carriage
/// return at end of line is ignored: Unity writes LF where `core.autocrlf` expects CRLF.
fn is_line_ending_only(ctx: &Ctx, workspace: &Path, code: &str, path: &str) -> bool {
    code == WORKTREE_MODIFIED_CODE
        && git_succeeds(
            ctx,
            workspace,
            &[git::DIFF, "--ignore-cr-at-eol", git::QUIET_FLAG, "--", path],
        )
        .unwrap_or(false)
}

/// What an open Unity editor produces on its own: the `.meta` of an asset that arrived without
/// one (untracked) and the files of `UNITY_EDITOR_OWNED`.
fn is_editor_noise(code: &str, path: &str) -> bool {
    (code == UNTRACKED_CODE && path.ends_with(META_SUFFIX)) || is_unity_editor_owned(path)
}

/// The untracked `.meta` files a failed `git switch` says it would overwrite.
fn overwritten_metas(stderr: &str) -> Vec<String> {
    let mut metas = Vec::new();
    let mut listing = false;
    for line in stderr.lines() {
        if line.contains(OVERWRITTEN_HEADER) {
            listing = true;
        } else if listing && line.starts_with('\t') {
            let path = line.trim();
            if path.ends_with(META_SUFFIX) && !path.contains("..") {
                metas.push(path.to_string());
            }
        } else if listing {
            listing = false;
        }
    }
    metas
}

/// `git switch`. In a Unity project, when untracked `.meta` files of the editor block it because
/// the target branch tracks them, those files are removed and the switch is tried once more.
#[cfg(test)]
fn switch(ctx: &Ctx, workspace: &Path, args: &[&str]) -> anyhow::Result<()> {
    switch_with(ctx, workspace, args, false)
}

/// `switch`, with `--force` (local changes of tracked files are discarded) when `force` is set.
fn switch_with(ctx: &Ctx, workspace: &Path, args: &[&str], force: bool) -> anyhow::Result<()> {
    let mut forced: Vec<&str> = args.to_vec();
    if force {
        forced.insert(1, git::FORCE_FLAG);
    }
    let args = forced.as_slice();
    let output = git_output(ctx, workspace, args)?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let metas = if is_unity_project(workspace) {
        overwritten_metas(&stderr)
    } else {
        Vec::new()
    };
    if metas.is_empty() {
        return Err(typed(
            ExitStatus::UpstreamFailure,
            format!("{GIT_FAILED_MESSAGE}: {}", stderr.trim()),
        ));
    }
    for meta in metas {
        if let Err(error) = std::fs::remove_file(workspace.join(&meta)) {
            tracing::warn!(%meta, %error, "cannot remove the untracked meta file");
        }
    }
    git_stdout(ctx, workspace, args).map(|_| ())
}

fn files_text(files: &[String]) -> String {
    let mut lines: Vec<String> = files
        .iter()
        .take(FILES_SHOWN)
        .map(|file| format!("- `{file}`"))
        .collect();
    if files.len() > FILES_SHOWN {
        lines.push(format!("- ... et {} autres", files.len() - FILES_SHOWN));
    }
    lines.join("\n")
}

fn output(value: &impl serde::Serialize) -> anyhow::Result<CommandOutput> {
    Ok(CommandOutput::text(serde_json::to_string(value)?))
}

fn switched(branch: &str, base: &str, created: bool) -> anyhow::Result<CommandOutput> {
    output(&CheckoutOutcome {
        base,
        blocked: false,
        blocked_reason: None,
        branch,
        created,
        files: None,
        message: None,
    })
}

/// Puts the main checkout on the branch of the ticket. A dirty checkout on another branch is
/// reported as `blocked` and left untouched.
pub(super) fn git_checkout(ctx: &Ctx, key: &str) -> anyhow::Result<CommandOutput> {
    let force = is_test_checkout(&ctx.workspace());
    keeping_editor_version(ctx, force, || checkout_in(ctx, key, force))
}

/// True when `workspace` is the test checkout of a registered project: a disposable clone owned by
/// the Unity harness, whose local changes (the editor rewrites tracked files) are discarded.
fn is_test_checkout(workspace: &Path) -> bool {
    let Ok(state_dir) = aidp_gateway::paths::state_dir() else {
        return false;
    };
    let wanted = path_key(&workspace.to_string_lossy());
    aidp_gateway::projects::Projects::load(&state_dir)
        .list()
        .iter()
        .filter_map(|project| project.test_checkout.as_deref())
        .any(|path| path_key(path) == wanted)
}

/// Runs `body`; with `force`, the editor's `ProjectSettings/ProjectVersion.txt` survives the
/// switch (saved before, written back after) and is marked `skip-worktree` so it stays clean and
/// the editor never asks for a migration.
fn keeping_editor_version<T>(
    ctx: &Ctx,
    force: bool,
    body: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    if !force {
        return body();
    }
    let workspace = ctx.workspace();
    let file = workspace.join(UNITY_PROJECT_MARKER);
    let saved = match std::fs::read(&file) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(editor_version_error("read", &file, &error)),
    };
    mark_editor_version(ctx, &workspace, NO_SKIP_WORKTREE);
    let result = body();
    let Some(bytes) = saved else {
        return result;
    };
    if let Err(error) = std::fs::write(&file, bytes) {
        tracing::warn!(file = %file.display(), %error, "editor version not restored");
        return result.and(Err(editor_version_error("restore", &file, &error)));
    }
    mark_editor_version(ctx, &workspace, git::SKIP_WORKTREE_FLAG);
    result
}

fn editor_version_error(action: &str, file: &Path, error: &std::io::Error) -> anyhow::Error {
    typed(
        ExitStatus::Internal,
        format!("cannot {action} {}: {error}", file.display()),
    )
}

/// Sets `flag` on the editor version file in the index; a refusal is only logged.
fn mark_editor_version(ctx: &Ctx, workspace: &Path, flag: &str) {
    let args = [git::UPDATE_INDEX, flag, UNITY_PROJECT_MARKER];
    if let Err(error) = git_stdout(ctx, workspace, &args) {
        tracing::warn!(%flag, %error, "cannot mark the editor version file");
    }
}

/// Brings the checked-out `branch` to `origin/<branch>`: a fast-forward, else a hard reset in a
/// test checkout (`force`), else a `blocked` output so no test runs on stale code.
fn sync_with_origin(
    ctx: &Ctx,
    workspace: &Path,
    branch: &str,
    base: &str,
    force: bool,
) -> anyhow::Result<Option<CommandOutput>> {
    let remote_ref = format!("{ORIGIN_REMOTE}/{branch}");
    if !git_succeeds(ctx, workspace, &verify_args(&remote_ref))?
        || git_succeeds(
            ctx,
            workspace,
            &[git::MERGE, git::FF_ONLY_FLAG, &remote_ref],
        )?
    {
        return Ok(None);
    }
    if force {
        git_stdout(ctx, workspace, &[GIT_RESET, git::HARD_FLAG, &remote_ref])?;
        return Ok(None);
    }
    if git_succeeds(
        ctx,
        workspace,
        &[
            git::MERGE_BASE,
            git::IS_ANCESTOR_FLAG,
            git::HEAD_REF,
            &remote_ref,
        ],
    )? {
        let files = dirty_files(ctx, workspace)?;
        if !files.is_empty() {
            return blocked_dirty(branch, base, branch, files).map(Some);
        }
    }
    let reason = CheckoutReason::Stale;
    let message = format!(
        "blocked: {reason}. `{branch}` ne peut pas avancer jusqu'à `{remote_ref}` (historique divergent) : le test ne tournerait pas sur le dernier code."
    );
    output(&CheckoutOutcome {
        base,
        blocked: true,
        blocked_reason: Some(reason),
        branch,
        created: false,
        files: None,
        message: Some(message),
    })
    .map(Some)
}

/// The checkout is left alone: `current` has local changes to commit or drop first.
fn blocked_dirty(
    branch: &str,
    base: &str,
    current: &str,
    files: Vec<String>,
) -> anyhow::Result<CommandOutput> {
    let reason = CheckoutReason::Dirty;
    let message = format!(
        "blocked: {reason}. Le checkout principal a des modifications locales sur `{current}` :\n{}\nValide-les ou jette-les, puis relance.",
        files_text(&files)
    );
    output(&CheckoutOutcome {
        base,
        blocked: true,
        blocked_reason: Some(reason),
        branch,
        created: false,
        files: Some(files),
        message: Some(message),
    })
}

fn checkout_in(ctx: &Ctx, key: &str, force: bool) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    // The branch comes from a dev worktree and was pushed: it may not exist in this clone yet.
    // Best effort, a clone without network goes on with the refs it has.
    let _ = git_output(ctx, &workspace, &[git::FETCH, ORIGIN_REMOTE]);
    let branch = ticket_branch(ctx, key)?;
    let base = match super::base_branch_of(ctx, key) {
        Some(own) => own,
        None => base_branch(ctx, &workspace)?,
    };
    if base.is_empty() || base.starts_with('-') {
        return Err(typed(
            ExitStatus::Usage,
            format!("{INVALID_BASE_MESSAGE}: {base:?}"),
        ));
    }
    let current = current_branch(ctx, &workspace)?;
    if current == branch {
        if let Some(blocked) = sync_with_origin(ctx, &workspace, &branch, &base, force)? {
            return Ok(blocked);
        }
        return switched(&branch, &base, false);
    }
    let files = if force {
        Vec::new()
    } else {
        dirty_files(ctx, &workspace)?
    };
    if !files.is_empty() {
        return blocked_dirty(&branch, &base, &current, files);
    }
    let local_ref = format!("{LOCAL_REF_PREFIX}{branch}");
    if git_succeeds(ctx, &workspace, &verify_args(&local_ref))? {
        switch_with(ctx, &workspace, &[git::SWITCH, &branch], force)?;
        // Pushed fixes of the dev worktree reach a branch reused from an earlier test.
        if let Some(blocked) = sync_with_origin(ctx, &workspace, &branch, &base, force)? {
            return Ok(blocked);
        }
        return switched(&branch, &base, false);
    }
    let listed = git_stdout(
        ctx,
        &workspace,
        &[git::LS_REMOTE, GIT_HEADS_FLAG, ORIGIN_REMOTE, &branch],
    )?;
    if listed.trim().is_empty() {
        let _ = git_output(ctx, &workspace, &[git::FETCH, ORIGIN_REMOTE, &base]);
        let remote_base = format!("{ORIGIN_REMOTE}/{base}");
        let start = if git_succeeds(ctx, &workspace, &verify_args(&remote_base))? {
            remote_base
        } else {
            base.clone()
        };
        switch_with(
            ctx,
            &workspace,
            &[
                git::SWITCH,
                GIT_CREATE_FLAG,
                &branch,
                git::NO_TRACK_FLAG,
                &start,
            ],
            force,
        )?;
        return switched(&branch, &base, true);
    }
    git_stdout(ctx, &workspace, &[git::FETCH, ORIGIN_REMOTE, &branch])?;
    let remote_ref = format!("{ORIGIN_REMOTE}/{branch}");
    let base_ref = format!("{ORIGIN_REMOTE}/{base}");
    refuse_foreign_commits(ctx, &workspace, &remote_ref, &base_ref)?;
    switch_with(ctx, &workspace, &[git::SWITCH, &branch], force)?;
    switched(&branch, &base, false)
}

/// Refuses `remote_ref` when a commit of it outside `base_ref` has another author.
pub(super) fn refuse_foreign_commits(
    ctx: &Ctx,
    workspace: &Path,
    remote_ref: &str,
    base_ref: &str,
) -> anyhow::Result<()> {
    let excluded_base = format!("{EXCLUDE_MARK}{base_ref}");
    let emails = git_stdout(
        ctx,
        workspace,
        &[
            git::LOG,
            remote_ref,
            &excluded_base,
            GIT_AUTHOR_EMAIL_FORMAT,
        ],
    )?;
    let own_email = git_stdout(ctx, workspace, &[GIT_CONFIG, git::USER_EMAIL_KEY])?;
    let foreign = foreign_authors(&emails, &own_email);
    if foreign.is_empty() {
        return Ok(());
    }
    Err(typed(
        ExitStatus::NegativeVerdict,
        format!("{remote_ref} carries commits from {}", foreign.join(", ")),
    ))
}

/// Gives the main checkout back to the base branch when it is clean. Otherwise it stays as it is
/// and the issue gets a comment saying so. A dirty checkout is never an error.
pub(super) fn git_restore(ctx: &Ctx, key: &str) -> anyhow::Result<CommandOutput> {
    let force = is_test_checkout(&ctx.workspace());
    keeping_editor_version(ctx, force, || restore_in(ctx, key, force))
}

fn restore_in(ctx: &Ctx, key: &str, force: bool) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    let base = base_branch(ctx, &workspace)?;
    let current = current_branch(ctx, &workspace)?;
    if force {
        return detach_on_base(ctx, &workspace, &base, &current);
    }
    if current.is_empty() || current == base {
        let pulled = pull_base(ctx, &workspace, &base);
        return output(&RestoreOutcome {
            base: &base,
            pulled: Some(pulled),
            reason: Some(CheckoutReason::AlreadyOnBase),
            ..RestoreOutcome::default()
        });
    }
    let files = dirty_files(ctx, &workspace)?;
    if !files.is_empty() {
        let message = format!(
            "Le checkout principal reste sur `{current}` (base `{base}`) : il a des modifications locales.\n{}",
            files_text(&files)
        );
        let commented = comment_on_issue(ctx, key, &message);
        return output(&RestoreOutcome {
            base: &base,
            branch: Some(&current),
            commented: Some(commented),
            files: Some(files),
            message: Some(message),
            reason: Some(CheckoutReason::Dirty),
            ..RestoreOutcome::default()
        });
    }
    switch_with(ctx, &workspace, &[git::SWITCH, &base], force)?;
    let pulled = pull_base(ctx, &workspace, &base);
    output(&RestoreOutcome {
        base: &base,
        from: Some(&current),
        pulled: Some(pulled),
        restored: true,
        ..RestoreOutcome::default()
    })
}

/// A test checkout detaches on the fetched `origin/<base>`: another worktree (the interactive
/// checkout) usually holds `<base>`, which `git switch <base>` refuses.
fn detach_on_base(
    ctx: &Ctx,
    workspace: &Path,
    base: &str,
    current: &str,
) -> anyhow::Result<CommandOutput> {
    let pulled = git_succeeds(ctx, workspace, &[git::FETCH, ORIGIN_REMOTE, base]).unwrap_or(false);
    let remote_base = format!("{ORIGIN_REMOTE}/{base}");
    let target = if git_succeeds(ctx, workspace, &verify_args(&remote_base))? {
        remote_base
    } else {
        base.to_string()
    };
    switch_with(
        ctx,
        workspace,
        &[git::SWITCH, git::DETACH_FLAG, &target],
        true,
    )?;
    output(&RestoreOutcome {
        base,
        from: Some(current),
        pulled: Some(pulled),
        restored: true,
        ..RestoreOutcome::default()
    })
}

/// Explicit fetch then `git merge --ff-only origin/<base>` (never `pull`: concurrent fetches
/// leave several heads in FETCH_HEAD), so the next test starts from `origin/<base>`.
/// Best effort: false when it could not (no network, diverged, dirty).
fn pull_base(ctx: &Ctx, workspace: &Path, base: &str) -> bool {
    let remote_ref = format!("{ORIGIN_REMOTE}/{base}");
    git_succeeds(ctx, workspace, &[git::FETCH, ORIGIN_REMOTE, base]).unwrap_or(false)
        && git_succeeds(
            ctx,
            workspace,
            &[git::MERGE, git::FF_ONLY_FLAG, &remote_ref],
        )
        .unwrap_or(false)
}

/// Best effort: a comment that cannot be posted never fails the restore.
fn comment_on_issue(ctx: &Ctx, key: &str, text: &str) -> bool {
    let Some(vault) = aidp_core::vault::resolve(ctx.vault_flag(), &ctx.workspace()) else {
        return false;
    };
    let Ok(store) = aidp_tickets::store::TicketStore::open(&vault.root) else {
        return false;
    };
    crate::commands::ticket_github::comment(&store, key, None, Some(text), false).is_ok()
}

#[cfg(test)]
#[path = "../../../tests/unit/flow_checkout_tests.rs"]
mod tests;
