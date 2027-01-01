//! Publishes a ticket branch without `git push`: the committed worktree becomes one commit that
//! GitHub creates and signs through its GraphQL API, then the worktree lands on that commit.

use crate::graphql_reply::graphql_errors;
use crate::models::commit_message::CommitMessage;
use crate::models::committable_branch::CommittableBranch;
use crate::models::constants::branch_publish::*;
use crate::models::constants::gh_args::{
    API_COMMAND, ERROR_SEPARATOR, GRAPHQL_COMMAND, GRAPHQL_FAILED, INPUT_FLAG, METHOD_FLAG,
};
use crate::models::constants::gh_flow::POST_METHOD;
use crate::models::create_commit_on_branch_input::CreateCommitOnBranchInput;
use crate::models::create_ref_input::CreateRefInput;
use crate::models::diff_entry::DiffEntry;
use crate::models::file_addition::FileAddition;
use crate::models::file_changes::FileChanges;
use crate::models::file_deletion::FileDeletion;
use crate::models::flow_push_report::FlowPushReport;
use crate::models::github_repository::GithubRepository;
use crate::models::graphql_input::GraphqlInput;
use crate::models::graphql_request::GraphqlRequest;
use crate::models::publish_context::PublishContext;
use crate::models::wire_envelope::WireEnvelope;
use crate::IntegrationError;
use aidp_core::bounded_process::finish_whole;
use aidp_core::models::constants::git::{
    CAT_FILE, CONFIG_FLAG, DIFF, FETCH, HEAD_REF, IS_ANCESTOR_FLAG, LOCAL_REF_PREFIX, LOG,
    MERGE_BASE, ORIGIN_REF_PREFIX, ORIGIN_REMOTE, PRUNE_FLAG, QUIET_FLAG, REV_PARSE, SHORT_FLAG,
    SYMBOLIC_REF, VERIFY_FLAG,
};
use aidp_core::models::enums::exit_status::ExitStatus;
use aidp_core::tool_client::ToolClient;
use aidp_core::TypedExit;
use aidp_core::{models::process::ProcessSpec, process_runner::ProcessRunner};
use aidp_util::programs::GIT_PROGRAM;
use aidp_util::repo_slug::RepoSlug;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Write as _;
use std::path::Path;
use std::process::Output;

/// [`publish`] with a private scratch directory for the request bodies, removed afterwards.
pub fn publish_in(
    runner: &dyn ProcessRunner,
    workspace: &Path,
    expected_branch: Option<&str>,
    base: Option<&str>,
) -> anyhow::Result<FlowPushReport> {
    let scratch = tempfile::tempdir()?;
    let context = PublishContext {
        runner,
        workspace,
        scratch: scratch.path(),
    };
    publish(&context, expected_branch, base)
}

/// Publishes the committed state of the worktree's branch and lands the worktree on the result.
/// Refuses a detached HEAD, another branch than `expected_branch`, and the default branch.
/// A new branch starts where it leaves `base` (the default branch when `None`): a bug ticket's
/// branch leaves its parent's branch.
pub fn publish(
    context: &PublishContext<'_>,
    expected_branch: Option<&str>,
    base: Option<&str>,
) -> anyhow::Result<FlowPushReport> {
    let branch = current_branch(context)?;
    if let Some(expected) = expected_branch.filter(|expected| *expected != branch) {
        return Err(conflict(format!("{WRONG_BRANCH} `{expected}`: `{branch}`")));
    }
    let repository = origin_repository(context)?;
    let (repository_id, default_branch) = repository_target(context, &repository)?;
    if branch == default_branch {
        return Err(conflict(format!("{DEFAULT_BRANCH_REFUSED} `{branch}`")));
    }
    git(context, &[FETCH, ORIGIN_REMOTE, PRUNE_FLAG])?;
    let remote_ref = format!("{ORIGIN_REF_PREFIX}{branch}");
    let remote_head = git_optional(context, &[REV_PARSE, VERIFY_FLAG, QUIET_FLAG, &remote_ref])?;
    let expected_head = match &remote_head {
        Some(head) => head.clone(),
        None => {
            let base_branch = base
                .filter(|name| !name.trim().is_empty())
                .unwrap_or(&default_branch);
            let default_ref = format!("{ORIGIN_REF_PREFIX}{base_branch}");
            git_text(context, &[MERGE_BASE, HEAD_REF, &default_ref])?
        }
    };
    let changes = collect_changes(context, &expected_head)?;
    if changes.is_empty() {
        if remote_head.is_none() {
            return Err(nothing_to_publish(&default_branch));
        }
        git(context, &[RESET, SOFT_FLAG, &remote_ref])?;
        return Ok(FlowPushReport {
            branch,
            sha: expected_head,
            changed: false,
        });
    }
    if remote_head.is_some()
        && !git_succeeds(
            context,
            &[MERGE_BASE, IS_ANCESTOR_FLAG, &expected_head, HEAD_REF],
        )?
    {
        return Err(conflict(format!(
            "{ORIGIN_REMOTE}{REMOTE_BRANCH_SEPARATOR}{branch} {REMOTE_MOVED}"
        )));
    }
    let last_message = git_text(context, &[LOG, LAST_COMMIT_FLAG, MESSAGE_FORMAT, HEAD_REF])?;
    if remote_head.is_none() {
        create_ref(context, &repository_id, &branch, &expected_head)?;
    }
    let request = create_commit_request(
        &repository,
        &branch,
        &expected_head,
        commit_message(&last_message, &branch),
        changes,
    );
    let reply = graphql(context, CREATE_COMMIT_REQUEST_FILE, &request)?;
    let oid = reply
        .data
        .and_then(|data| data.create_commit_on_branch)
        .and_then(|created| created.commit)
        .and_then(|commit| commit.oid);
    let sha = required(oid, NO_COMMIT_OID)?;
    git(context, &[FETCH, ORIGIN_REMOTE, &branch])?;
    git(context, &[RESET, SOFT_FLAG, &sha])?;
    Ok(FlowPushReport {
        branch,
        sha,
        changed: true,
    })
}

/// The `owner/name` an `origin` URL names, HTTPS (with or without a credential) or SSH.
pub fn parse_owner_repo(remote_url: &str) -> Option<GithubRepository> {
    RepoSlug::from_remote_url(remote_url).map(|slug| GithubRepository {
        owner: slug.owner().to_string(),
        name: slug.name().to_string(),
    })
}

/// The files `HEAD` changes against `base`: whole committed contents, base64 encoded, and deletions.
/// A rename is a deletion plus an addition; a submodule has no blob and is left out.
pub fn collect_changes(context: &PublishContext<'_>, base: &str) -> anyhow::Result<FileChanges> {
    let listing = git_bytes(
        context,
        &[
            CONFIG_FLAG,
            LITERAL_PATHS,
            DIFF,
            NO_RENAMES_FLAG,
            RAW_FLAG,
            NO_ABBREV_FLAG,
            NUL_FLAG,
            base,
            HEAD_REF,
        ],
    )?;
    let mut changes = FileChanges::default();
    let mut files = Vec::new();
    for entry in raw_entries(&listing)? {
        if entry.status.starts_with(DELETED_STATUS) {
            changes.deletions.push(FileDeletion { path: entry.path });
        } else if entry.new_mode != GITLINK_MODE {
            files.push(entry);
        }
    }
    if files.is_empty() {
        return Ok(changes);
    }
    let objects: String = files
        .iter()
        .map(|file| format!("{}\n", file.new_sha))
        .collect();
    let sizes = cat_file_batch(context, BATCH_CHECK_FLAG, objects.clone())?;
    ensure_publishable(&files, &String::from_utf8_lossy(&sizes))?;
    let blobs = cat_file_batch(context, BATCH_FLAG, objects)?;
    let mut rest = blobs.as_slice();
    for DiffEntry { path, .. } in files {
        let (content, after) = next_blob(rest).ok_or_else(|| no_size(&path))?;
        rest = after;
        changes.additions.push(FileAddition {
            path,
            contents: base64::engine::general_purpose::STANDARD.encode(content),
        });
    }
    Ok(changes)
}

/// Refuses a file or a total over the publish limits, from the sizes alone.
fn ensure_publishable(files: &[DiffEntry], report: &str) -> anyhow::Result<()> {
    let mut lines = report.lines();
    let mut payload = 0u64;
    for DiffEntry { path, .. } in files {
        let size = lines
            .next()
            .and_then(object_size)
            .ok_or_else(|| no_size(path))?;
        if size > MAX_FILE_BYTES {
            return Err(conflict(format!(
                "`{path}` ({} MiB) {FILE_TOO_LARGE}",
                size / BYTES_PER_MEBIBYTE
            )));
        }
        payload += size.div_ceil(3) * 4;
        if payload > MAX_TOTAL_BASE64 as u64 {
            return Err(conflict(format!("{PAYLOAD_TOO_LARGE} `{path}`")));
        }
    }
    Ok(())
}

fn no_size(path: &str) -> anyhow::Error {
    IntegrationError::upstream(format!("{BAD_SIZE} `{path}`")).into()
}

/// The size a `<sha> blob <size>` header states; `None` for `<sha> missing`.
fn object_size(header: &str) -> Option<u64> {
    header.rsplit(' ').next()?.trim().parse().ok()
}

/// Splits the first `header\ncontent\n` record of a `cat-file --batch` output off the rest.
fn next_blob(batch: &[u8]) -> Option<(&[u8], &[u8])> {
    let end = batch.iter().position(|byte| *byte == b'\n')?;
    let header = std::str::from_utf8(&batch[..end]).ok()?;
    let size = usize::try_from(object_size(header)?).ok()?;
    let body = &batch[end + 1..];
    Some((body.get(..size)?, body.get(size + 1..)?))
}

/// The stdout of one `git cat-file` batch fed `objects` on stdin.
/// Stdin is written from a thread: git answers before it has read everything.
fn cat_file_batch(
    context: &PublishContext<'_>,
    mode: &str,
    objects: String,
) -> anyhow::Result<Vec<u8>> {
    let spec = ProcessSpec {
        cwd: Some(context.workspace.to_path_buf()),
        piped_stdin: true,
        piped_stdout: true,
        piped_stderr: true,
        owned_process_group: true,
        ..ProcessSpec::new(GIT_PROGRAM).args([CAT_FILE, mode])
    };
    let failed = |cause: String| {
        IntegrationError::upstream(format!(
            "{GIT_FAILED}: {GIT_PROGRAM} {CAT_FILE} {mode}: {cause}"
        ))
    };
    let mut child = context
        .runner
        .spawn(&spec)
        .map_err(|error| failed(error.to_string()))?;
    let writer = child
        .take_stdin()
        .map(|mut stdin| std::thread::spawn(move || stdin.write_all(objects.as_bytes())));
    let finished = finish_whole(&mut *child, &spec).map_err(|error| failed(error.to_string()))?;
    if !finished.success() {
        return Err(failed(finished.stderr_text().trim().to_string()).into());
    }
    match writer.map(std::thread::JoinHandle::join) {
        Some(Ok(Ok(()))) => Ok(finished.stdout),
        _ => Err(failed("stdin was not written".to_string()).into()),
    }
}

/// The entries of a `git diff --raw -z` listing: `:old new sha sha status`, then the path.
pub fn raw_entries(listing: &[u8]) -> anyhow::Result<Vec<DiffEntry>> {
    let tokens: Vec<&[u8]> = listing
        .split(|byte| *byte == NUL)
        .filter(|token| !token.is_empty())
        .collect();
    tokens
        .chunks_exact(2)
        .map(|record| -> anyhow::Result<DiffEntry> {
            let header = String::from_utf8_lossy(record[0]);
            let mut fields = header.split_whitespace().skip(1);
            let new_mode = fields.next().unwrap_or_default().to_string();
            let new_sha = fields.nth(1).unwrap_or_default().to_string();
            let status = fields.last().unwrap_or_default().to_string();
            let path = std::str::from_utf8(record[1]).map_err(|_| {
                let shown = String::from_utf8_lossy(record[1]);
                IntegrationError::upstream(format!("`{shown}` {PATH_NOT_UTF8}"))
            })?;
            Ok(DiffEntry {
                new_mode,
                new_sha,
                status,
                path: path.to_string(),
            })
        })
        .collect()
}

/// The commit message of a publish: the last local message, or a default naming the branch.
pub fn commit_message(text: &str, branch: &str) -> CommitMessage {
    let text = text.trim();
    if text.is_empty() {
        return CommitMessage {
            headline: format!("{DEFAULT_MESSAGE_PREFIX}{branch}"),
            body: None,
        };
    }
    let (headline, body) = text.split_once(HEADLINE_SEPARATOR).unwrap_or((text, ""));
    let body = body.trim();
    CommitMessage {
        headline: headline.trim().to_string(),
        body: (!body.is_empty()).then(|| body.to_string()),
    }
}

/// The `createCommitOnBranch` request of one publish.
pub fn create_commit_request(
    repository: &GithubRepository,
    branch: &str,
    expected_head: &str,
    message: CommitMessage,
    changes: FileChanges,
) -> GraphqlRequest<GraphqlInput<CreateCommitOnBranchInput>> {
    GraphqlRequest {
        query: CREATE_COMMIT_MUTATION,
        variables: GraphqlInput {
            input: CreateCommitOnBranchInput {
                branch: CommittableBranch {
                    repository_name_with_owner: repository.name_with_owner(),
                    branch_name: branch.to_string(),
                },
                message,
                expected_head_oid: expected_head.to_string(),
                file_changes: changes,
            },
        },
    }
}

/// The `createRef` request creating `branch` at `oid`.
pub fn create_ref_request(
    repository_id: &str,
    branch: &str,
    oid: &str,
) -> GraphqlRequest<GraphqlInput<CreateRefInput>> {
    GraphqlRequest {
        query: CREATE_REF_MUTATION,
        variables: GraphqlInput {
            input: CreateRefInput {
                repository_id: repository_id.to_string(),
                name: format!("{LOCAL_REF_PREFIX}{branch}"),
                oid: oid.to_string(),
            },
        },
    }
}

fn conflict(message: String) -> anyhow::Error {
    IntegrationError::conflict(message).into()
}

/// A negative verdict (exit 6): the flow escalates with this reason instead of retrying.
fn nothing_to_publish(default_branch: &str) -> anyhow::Error {
    TypedExit {
        status: ExitStatus::NegativeVerdict,
        message: format!("{NOTHING_TO_PUBLISH} {default_branch}"),
    }
    .into()
}

fn current_branch(context: &PublishContext<'_>) -> anyhow::Result<String> {
    git_optional(context, &[SYMBOLIC_REF, QUIET_FLAG, SHORT_FLAG, HEAD_REF])?
        .ok_or_else(|| conflict(DETACHED_HEAD.to_string()))
}

fn origin_repository(context: &PublishContext<'_>) -> anyhow::Result<GithubRepository> {
    let url = git_optional(context, &[CONFIG, GET_FLAG, ORIGIN_URL_KEY])?
        .ok_or_else(|| IntegrationError::not_found(NO_ORIGIN.to_string()))?;
    parse_owner_repo(&url)
        .ok_or_else(|| IntegrationError::not_found(UNPARSABLE_ORIGIN.to_string()).into())
}

/// The node id and the default branch of `repository`.
fn repository_target(
    context: &PublishContext<'_>,
    repository: &GithubRepository,
) -> anyhow::Result<(String, String)> {
    let request = GraphqlRequest {
        query: REPOSITORY_QUERY,
        variables: repository.clone(),
    };
    let reply = graphql(context, REPOSITORY_REQUEST_FILE, &request)?;
    let target = reply
        .data
        .and_then(|data| data.repository)
        .unwrap_or_default();
    Ok((
        required(target.id, NO_REPOSITORY_ID)?,
        required(
            target.default_branch_ref.and_then(|branch| branch.name),
            NO_DEFAULT_BRANCH,
        )?,
    ))
}

fn create_ref(
    context: &PublishContext<'_>,
    repository_id: &str,
    branch: &str,
    oid: &str,
) -> anyhow::Result<()> {
    graphql(
        context,
        CREATE_REF_REQUEST_FILE,
        &create_ref_request(repository_id, branch, oid),
    )
    .map(|_| ())
}

/// Sends `request` with `gh api graphql`, its body in a scratch file; GraphQL errors are upstream failures.
fn graphql(
    context: &PublishContext<'_>,
    file_name: &str,
    request: &impl Serialize,
) -> anyhow::Result<WireEnvelope> {
    let body_path = context.scratch.join(file_name);
    std::fs::write(&body_path, serde_json::to_vec(request)?).map_err(IntegrationError::from)?;
    let body_argument = body_path.to_string_lossy().to_string();
    let output = run(
        ToolClient::gh(context.runner).within(context.workspace),
        &[
            API_COMMAND,
            GRAPHQL_COMMAND,
            METHOD_FLAG,
            POST_METHOD,
            INPUT_FLAG,
            &body_argument,
        ],
    );
    let _ = std::fs::remove_file(&body_path);
    let output = output?;
    let reply: Value = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);
    let errors = graphql_errors(&reply);
    if !errors.is_empty() {
        return Err(IntegrationError::upstream(format!(
            "{GRAPHQL_FAILED}: {}",
            errors.join(ERROR_SEPARATOR)
        ))
        .into());
    }
    if !output.status.success() {
        return Err(IntegrationError::upstream(format!(
            "{GH_FAILED}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
        .into());
    }
    Ok(WireEnvelope::deserialize(reply).unwrap_or_default())
}

fn required(value: Option<String>, missing: &str) -> anyhow::Result<String> {
    value
        .filter(|text| !text.is_empty())
        .ok_or_else(|| IntegrationError::upstream(missing.to_string()).into())
}

fn run(tool: ToolClient<'_>, args: &[&str]) -> anyhow::Result<Output> {
    tool.output(args)
        .map_err(|error| IntegrationError::from(error).into())
}

fn git_output(context: &PublishContext<'_>, args: &[&str]) -> anyhow::Result<Output> {
    run(ToolClient::git(context.runner, context.workspace), args)
}

/// The stdout of a git call that must succeed.
fn git_bytes(context: &PublishContext<'_>, args: &[&str]) -> anyhow::Result<Vec<u8>> {
    let output = git_output(context, args)?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(IntegrationError::upstream(format!(
        "{GIT_FAILED}: {GIT_PROGRAM} {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr).trim()
    ))
    .into())
}

fn git(context: &PublishContext<'_>, args: &[&str]) -> anyhow::Result<()> {
    git_bytes(context, args).map(|_| ())
}

fn git_text(context: &PublishContext<'_>, args: &[&str]) -> anyhow::Result<String> {
    Ok(String::from_utf8_lossy(&git_bytes(context, args)?)
        .trim()
        .to_string())
}

/// The trimmed stdout of a git call, `None` when it exits non-zero.
fn git_optional(context: &PublishContext<'_>, args: &[&str]) -> anyhow::Result<Option<String>> {
    let output = git_output(context, args)?;
    Ok(output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string()))
}

fn git_succeeds(context: &PublishContext<'_>, args: &[&str]) -> anyhow::Result<bool> {
    Ok(git_output(context, args)?.status.success())
}

#[cfg(test)]
#[path = "../tests/unit/branch_publish_tests.rs"]
mod tests;
