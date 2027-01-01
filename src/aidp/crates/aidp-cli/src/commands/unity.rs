//! `aidp unity test`, `ready`, `sync` and `restore`: thin front over the `aidp-unity` crate.

use crate::args::common::{PatchArgs, ProjectDir};
use crate::args::unity::{UnityCowOp, UnityOp};
use crate::ctx::Ctx;
use crate::models::command_output::CommandOutput;
use aidp_core::models::enums::exit_status::ExitStatus;
use aidp_gateway_base::json_store::JsonStore;
use aidp_unity::ci_runs::{default_root, progress_file, prune, run_dir};
use aidp_unity::inspect::{
    inspect_anim, inspect_animator_with_index, inspect_audio, inspect_build_with_index,
    inspect_dependencies, inspect_health, inspect_palette_with_index, inspect_prefab,
    inspect_scenes_with_index, inspect_scriptable_table_with_index, inspect_sprites,
    list_animators_with_index, list_anims, list_prefabs, list_scriptable_types_with_index,
    patch_prefab, patch_scriptable, PaletteOptions, PrefabFieldPatch, ProjectIndex,
};
use aidp_unity::models::constants::ci_tests::{
    HEAD_REF_ENV, REF_NAME_ENV, REPOSITORY_ENV, RUN_FILE, RUN_ID_ENV, SERVER_URL_ENV,
};
use aidp_unity::models::CiRunInfo;
use aidp_unity::{
    error::UnityError, ready::ensure_ready, runner::run_tests, sync::sync_project, TestMode,
    TestPlatform, TestRunRequest, UnityReadyRequest, UnitySyncMode, UnitySyncRequest,
};
use std::path::{Path, PathBuf};

pub fn run(ctx: &Ctx, op: UnityOp) -> anyhow::Result<CommandOutput> {
    match op {
        UnityOp::Test {
            mode,
            platform,
            project: ProjectDir { project },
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
            project: ProjectDir { project },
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
        UnityOp::Health {
            project: ProjectDir { project },
        } => json(&inspect_health(&ctx.absolute(&project))?),
        UnityOp::Deps {
            project: ProjectDir { project },
            path,
        } => json(&inspect_dependencies(&ctx.absolute(&project), &path)?),
        UnityOp::Sprites {
            project: ProjectDir { project },
        } => json(&inspect_sprites(&ctx.absolute(&project))?),
        UnityOp::Audio {
            project: ProjectDir { project },
        } => json(&inspect_audio(&ctx.absolute(&project))?),
        UnityOp::Prefabs {
            project: ProjectDir { project },
        } => with_index(ctx, &project, |root, index| Ok(list_prefabs(root, index))),
        UnityOp::Prefab {
            project: ProjectDir { project },
            path,
        } => with_index(ctx, &project, |root, index| {
            inspect_prefab(root, index, &path)
        }),
        UnityOp::PrefabPatch {
            project: ProjectDir { project },
            path,
            patch:
                PatchArgs {
                    file_id,
                    property,
                    value,
                    patches_json,
                    dry_run,
                },
        } => {
            let patches = patches_of(file_id, property, value, patches_json)?;
            json(&patch_prefab(
                &ctx.absolute(&project),
                &path,
                &patches,
                dry_run,
            )?)
        }
        UnityOp::Anims {
            project: ProjectDir { project },
        } => with_index(ctx, &project, |root, index| Ok(list_anims(root, index))),
        UnityOp::Anim {
            project: ProjectDir { project },
            path,
        } => with_index(ctx, &project, |root, index| {
            inspect_anim(root, index, &path)
        }),
        UnityOp::Animators {
            project: ProjectDir { project },
        } => with_index(ctx, &project, |root, index| {
            Ok(list_animators_with_index(root, index))
        }),
        UnityOp::Animator {
            project: ProjectDir { project },
            path,
        } => with_index(ctx, &project, |root, index| {
            inspect_animator_with_index(root, index, &path)
        }),
        UnityOp::Scriptables {
            project: ProjectDir { project },
        } => with_index(ctx, &project, |root, index| {
            Ok(list_scriptable_types_with_index(root, index))
        }),
        UnityOp::ScriptableTable {
            project: ProjectDir { project },
            script,
        } => with_index(ctx, &project, |root, index| {
            inspect_scriptable_table_with_index(root, index, &script)
        }),
        UnityOp::ScriptablePatch {
            project: ProjectDir { project },
            path,
            patch:
                PatchArgs {
                    file_id,
                    property,
                    value,
                    patches_json,
                    dry_run,
                },
        } => {
            let patches = patches_of(file_id, property, value, patches_json)?;
            json(&patch_scriptable(
                &ctx.absolute(&project),
                &path,
                &patches,
                dry_run,
            )?)
        }
        UnityOp::Scenes {
            project: ProjectDir { project },
        } => with_index(ctx, &project, inspect_scenes_with_index),
        UnityOp::Palette {
            project: ProjectDir { project },
            palette,
            palette_file,
            tolerance,
        } => {
            let options = PaletteOptions {
                tolerance,
                ..PaletteOptions::from_text(palette.as_deref(), palette_file)?
            };
            with_index(ctx, &project, |root, index| {
                inspect_palette_with_index(root, index, &options)
            })
        }
        UnityOp::Build {
            project: ProjectDir { project },
        } => with_index(ctx, &project, inspect_build_with_index),
        UnityOp::Sync {
            project: ProjectDir { project },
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
            project: ProjectDir { project },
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
            project: ProjectDir { project },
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
            project: ProjectDir { project },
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

/// Indexes the project once and prints what `read` finds in it.
fn with_index<T: serde::Serialize>(
    ctx: &Ctx,
    project: &Path,
    read: impl FnOnce(&Path, &ProjectIndex) -> Result<T, UnityError>,
) -> anyhow::Result<CommandOutput> {
    let root = ctx.absolute(project);
    let index = ProjectIndex::build(&root)?;
    json(&read(&root, &index)?)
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
