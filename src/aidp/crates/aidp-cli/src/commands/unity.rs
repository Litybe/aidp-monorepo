//! `aidp unity test`, `ready`, `sync` and `restore`: thin front over the `aidp-unity` crate.

use super::CommandOutput;
use crate::args::unity::{UnityCowOp, UnityOp};
use crate::ctx::Ctx;
use aidp_core::ExitStatus;
use aidp_gateway::json_store::JsonStore;
use aidp_unity::ci_runs::{default_root, progress_file, prune, run_dir};
use aidp_unity::inspect::{
    inspect_anim, inspect_animator_with_index, inspect_audio, inspect_build_with_index,
    inspect_dependencies, inspect_health, inspect_palette_with_index, inspect_prefab,
    inspect_scenes_with_index, inspect_scriptable_table_with_index, inspect_sprites,
    list_animators_with_index, list_anims, list_prefabs, list_scriptable_types_with_index,
    parse_palette_colors, patch_prefab, patch_scriptable, PaletteOptions, PrefabFieldPatch,
    ProjectIndex,
};
use aidp_unity::models::constants::ci_tests::{
    HEAD_REF_ENV, REF_NAME_ENV, REPOSITORY_ENV, RUN_FILE, RUN_ID_ENV, SERVER_URL_ENV,
};
use aidp_unity::models::CiRunInfo;
use aidp_unity::{
    ensure_ready, run_tests, sync_project, TestMode, TestPlatform, TestRunRequest,
    UnityReadyRequest, UnitySyncMode, UnitySyncRequest,
};
use std::path::PathBuf;

pub fn run(ctx: &Ctx, op: UnityOp) -> anyhow::Result<CommandOutput> {
    match op {
        UnityOp::Test {
            mode,
            platform,
            project,
            editor,
            out,
            known_failures,
            filter,
            timeout,
            max_flaky_reruns,
        } => {
            let mut request =
                TestRunRequest::new(mode, platform, ctx.absolute(&project), ctx.absolute(&out));
            request.editor = editor;
            request.known_failures = known_failures.map(|path| ctx.absolute(&path));
            request.filter = filter;
            request.timeout_seconds = timeout;
            request.max_flaky_reruns = max_flaky_reruns;
            if mode == TestMode::Batch {
                request.progress_dir = ci_progress_dir(request.platform);
            }
            let summary = run_tests(&request)?;
            Ok(verdict(serde_json::to_string(&summary)?, summary.ok))
        }
        UnityOp::Ready {
            project,
            branch,
            editor,
            no_open,
            timeout,
        } => {
            let mut request = UnityReadyRequest::new(ctx.absolute(&project));
            request.branch = branch;
            request.editor = editor;
            request.open_if_closed = !no_open;
            request.timeout_seconds = timeout;
            let report = ensure_ready(&*ctx.runner, &request)?;
            Ok(verdict(serde_json::to_string(&report)?, report.ok))
        }
        UnityOp::Health { project } => json(&inspect_health(&ctx.absolute(&project))?),
        UnityOp::Deps { project, path } => {
            json(&inspect_dependencies(&ctx.absolute(&project), &path)?)
        }
        UnityOp::Sprites { project } => json(&inspect_sprites(&ctx.absolute(&project))?),
        UnityOp::Audio { project } => json(&inspect_audio(&ctx.absolute(&project))?),
        UnityOp::Prefabs { project } => {
            let root = ctx.absolute(&project);
            json(&list_prefabs(&root, &ProjectIndex::build(&root)?))
        }
        UnityOp::Prefab { project, path } => {
            let root = ctx.absolute(&project);
            json(&inspect_prefab(&root, &ProjectIndex::build(&root)?, &path)?)
        }
        UnityOp::PrefabPatch {
            project,
            path,
            file_id,
            property,
            value,
            patches_json,
            dry_run,
        } => {
            let patches = patches_of(file_id, property, value, patches_json)?;
            json(&patch_prefab(
                &ctx.absolute(&project),
                &path,
                &patches,
                dry_run,
            )?)
        }
        UnityOp::Anims { project } => {
            let root = ctx.absolute(&project);
            json(&list_anims(&root, &ProjectIndex::build(&root)?))
        }
        UnityOp::Anim { project, path } => {
            let root = ctx.absolute(&project);
            json(&inspect_anim(&root, &ProjectIndex::build(&root)?, &path)?)
        }
        UnityOp::Animators { project } => {
            let root = ctx.absolute(&project);
            json(&list_animators_with_index(
                &root,
                &ProjectIndex::build(&root)?,
            ))
        }
        UnityOp::Animator { project, path } => {
            let root = ctx.absolute(&project);
            json(&inspect_animator_with_index(
                &root,
                &ProjectIndex::build(&root)?,
                &path,
            )?)
        }
        UnityOp::Scriptables { project } => {
            let root = ctx.absolute(&project);
            json(&list_scriptable_types_with_index(
                &root,
                &ProjectIndex::build(&root)?,
            ))
        }
        UnityOp::ScriptableTable { project, script } => {
            let root = ctx.absolute(&project);
            json(&inspect_scriptable_table_with_index(
                &root,
                &ProjectIndex::build(&root)?,
                &script,
            )?)
        }
        UnityOp::ScriptablePatch {
            project,
            path,
            file_id,
            property,
            value,
            patches_json,
            dry_run,
        } => {
            let patches = patches_of(file_id, property, value, patches_json)?;
            json(&patch_scriptable(
                &ctx.absolute(&project),
                &path,
                &patches,
                dry_run,
            )?)
        }
        UnityOp::Scenes { project } => {
            let root = ctx.absolute(&project);
            json(&inspect_scenes_with_index(
                &root,
                &ProjectIndex::build(&root)?,
            )?)
        }
        UnityOp::Palette {
            project,
            palette,
            palette_file,
            tolerance,
        } => {
            let root = ctx.absolute(&project);
            let options = PaletteOptions {
                custom_palette: palette
                    .as_deref()
                    .map(parse_palette_colors)
                    .transpose()?
                    .filter(|colors| !colors.is_empty()),
                palette_file,
                tolerance,
                ..PaletteOptions::default()
            };
            json(&inspect_palette_with_index(
                &root,
                &ProjectIndex::build(&root)?,
                &options,
            )?)
        }
        UnityOp::Build { project } => {
            let root = ctx.absolute(&project);
            json(&inspect_build_with_index(
                &root,
                &ProjectIndex::build(&root)?,
            )?)
        }
        UnityOp::Sync {
            project,
            target_ref,
            base,
            refresh_timeout,
        } => {
            let mut request =
                UnitySyncRequest::new(ctx.absolute(&project), UnitySyncMode::Checkout);
            request.target_ref = Some(target_ref);
            request.base_branch = base;
            request.refresh_timeout_seconds = refresh_timeout;
            let report = sync_project(&*ctx.runner, &request)?;
            Ok(verdict(serde_json::to_string(&report)?, report.passed))
        }
        UnityOp::Restore {
            project,
            base,
            refresh_timeout,
        } => {
            let mut request = UnitySyncRequest::new(ctx.absolute(&project), UnitySyncMode::Restore);
            request.base_branch = base;
            request.refresh_timeout_seconds = refresh_timeout;
            let report = sync_project(&*ctx.runner, &request)?;
            Ok(verdict(serde_json::to_string(&report)?, report.passed))
        }
        UnityOp::Cow { op } => run_cow(ctx, op),
    }
}

/// Under GitHub Actions, the folder the run publishes its test progress to; a failure is logged only.
fn ci_progress_dir(platform: TestPlatform) -> Option<PathBuf> {
    let variable = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let run_id = variable(RUN_ID_ENV)?;
    let root = default_root()?;
    let dir = run_dir(&root, &run_id)?;
    if let Err(error) = std::fs::create_dir_all(&dir) {
        tracing::warn!(%error, "CI test progress not published");
        return None;
    }
    let mut restarted = false;
    for platform in platform.expand() {
        restarted |= std::fs::remove_file(progress_file(&dir, platform)).is_ok();
    }
    let repository = variable(REPOSITORY_ENV).unwrap_or_default();
    let server = variable(SERVER_URL_ENV).unwrap_or_default();
    let info = CiRunInfo {
        url: format!("{server}/{repository}/actions/runs/{run_id}"),
        branch: variable(HEAD_REF_ENV)
            .or_else(|| variable(REF_NAME_ENV))
            .unwrap_or_default(),
        started_at: aidp_util::time::iso_millis(chrono::Utc::now()),
        repository,
        run_id,
    };
    let written = JsonStore::<Option<CiRunInfo>>::new(dir.join(RUN_FILE)).update(|stored| {
        if restarted || stored.is_none() {
            *stored = Some(info);
        }
    });
    if let Err(error) = written {
        tracing::warn!(%error, "CI test run not described");
    }
    prune(&root, &dir);
    Some(dir)
}

fn run_cow(ctx: &Ctx, op: UnityCowOp) -> anyhow::Result<CommandOutput> {
    match op {
        UnityCowOp::Doctor {
            project,
            cache_root,
        } => {
            let project = ctx.absolute(&project);
            let cache_root = cache_root.map(|path| ctx.absolute(&path));
            let git_common_dir = aidp_unity::cow::resolve_git_common_dir(&*ctx.runner, &project)?;
            let report = aidp_unity::cow::doctor(
                &*ctx.runner,
                &project,
                &git_common_dir,
                cache_root.as_deref(),
            );
            Ok(verdict(serde_json::to_string(&report)?, report.ok))
        }
        UnityCowOp::Seed {
            project,
            cache_root,
            force,
        } => {
            let project = ctx.absolute(&project);
            let cache_root = cache_root.map(|path| ctx.absolute(&path));
            let git_common_dir = aidp_unity::cow::resolve_git_common_dir(&*ctx.runner, &project)?;
            let report = aidp_unity::cow::seed(
                &*ctx.runner,
                &project,
                &git_common_dir,
                cache_root.as_deref(),
                force,
            )?;
            Ok(verdict(serde_json::to_string(&report)?, report.ok))
        }
        UnityCowOp::Hydrate {
            project,
            cache_root,
            force,
        } => {
            let project = ctx.absolute(&project);
            let cache_root = cache_root.map(|path| ctx.absolute(&path));
            let git_common_dir = aidp_unity::cow::resolve_git_common_dir(&*ctx.runner, &project)?;
            let report = aidp_unity::cow::hydrate(
                &*ctx.runner,
                &project,
                &git_common_dir,
                cache_root.as_deref(),
                force,
            )?;
            Ok(verdict(serde_json::to_string(&report)?, report.ok))
        }
    }
}

fn patches_of(
    file_id: Option<String>,
    property: Option<String>,
    value: Option<String>,
    patches_json: Option<String>,
) -> anyhow::Result<Vec<PrefabFieldPatch>> {
    match (file_id, property, value, patches_json) {
        (_, _, _, Some(raw)) => Ok(serde_json::from_str(&raw)?),
        (Some(file_id), Some(property_path), Some(value), None) => Ok(vec![PrefabFieldPatch {
            file_id,
            property_path,
            value,
        }]),
        _ => anyhow::bail!("pass --file-id, --property and --value, or --patches-json"),
    }
}

fn json(value: &impl serde::Serialize) -> anyhow::Result<CommandOutput> {
    Ok(CommandOutput::text(serde_json::to_string(value)?))
}

/// The JSON on stdout, and exit 1 when the verdict is not ok.
fn verdict(json: String, ok: bool) -> CommandOutput {
    let output = CommandOutput::text(json);
    if ok {
        output
    } else {
        output.with_exit(ExitStatus::Internal)
    }
}
