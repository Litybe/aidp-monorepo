//! An in-memory `git` for the tests: repositories live in memory, worktrees are real directories
//! on disk, and no process is spawned. It serves as a `ProcessRunner` and as a `Git` port.

mod commands;
mod merge;
mod porcelain;
mod state;

use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::{Arc, Mutex};

use aidp_core::git::Git;
use aidp_core::gitlog::Commit;
use aidp_core::models::constants::git::{
    ABBREV_REF_FLAG, DIFF, HEAD_REF, INDEX_FILE_ENV, IS_INSIDE_WORK_TREE_FLAG, LIST,
    NAME_ONLY_FLAG, PATH_SEPARATOR_ARG, PORCELAIN_FLAG, REV_PARSE, STATUS, WORKTREE,
    WORKTREE_LINE_PREFIX,
};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_core::tool_client::ToolError;

use crate::models::constants::fake_git as constants;
use aidp_util::programs::GIT_PROGRAM;
use commands::Reply;
use state::{Files, State};

#[cfg(windows)]
fn status_of(code: i32) -> std::process::ExitStatus {
    std::os::windows::process::ExitStatusExt::from_raw(code as u32)
}

#[cfg(unix)]
fn status_of(code: i32) -> std::process::ExitStatus {
    std::os::unix::process::ExitStatusExt::from_raw(code << 8)
}

/// Every `git` command is answered from memory; any other program, and any spawn, is refused.
/// A clone answers from the same repositories.
#[derive(Default, Clone)]
pub struct FakeGit {
    state: Arc<Mutex<State>>,
    unsupported: Arc<Mutex<Vec<String>>>,
}

impl FakeGit {
    pub fn new() -> Self {
        Self::default()
    }

    /// A repository at `workspace` holding `files` on `branch`, with a pushed bare remote at
    /// `origin` when given.
    pub fn seed(
        &self,
        workspace: &Path,
        origin: Option<&Path>,
        branch: &str,
        files: &[(&str, &str)],
    ) {
        let files: Files = files
            .iter()
            .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
            .collect();
        self.state
            .lock()
            .unwrap()
            .seed(workspace, origin, branch, &files);
    }

    /// Clones the seeded repository at `source` into `target`.
    pub fn clone_repo(&self, source: &Path, target: &Path) {
        self.state.lock().unwrap().clone_repo(source, target);
    }

    /// Runs `git args` in `cwd`; the trimmed stdout, or the failure.
    pub fn run(&self, cwd: &Path, args: &[&str]) -> Result<String, String> {
        let reply = self.execute(
            cwd,
            &args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>(),
        );
        if reply.code == 0 {
            Ok(reply.stdout.trim().to_string())
        } else {
            Err(format!("git {args:?}: {}{}", reply.stdout, reply.stderr))
        }
    }

    /// The bytes of `spec` (`revision:path`) in the repository at `cwd`.
    pub fn show(&self, cwd: &Path, spec: &str) -> Vec<u8> {
        let reply = self.execute(cwd, &[constants::CMD_SHOW.to_string(), spec.to_string()]);
        assert_eq!(reply.code, 0, "git show {spec}: {}", reply.stderr);
        reply.stdout.into_bytes()
    }

    /// Runs `git args` in `cwd` as a process would answer: exit status, stdout and stderr.
    pub fn exec(&self, cwd: &Path, args: &[String]) -> Output {
        let reply = self.execute(cwd, args);
        Self::output_of(reply)
    }

    fn output_of(reply: Reply) -> Output {
        Output {
            status: status_of(reply.code),
            stdout: reply.stdout.into_bytes(),
            stderr: reply.stderr.into_bytes(),
        }
    }

    fn refuse(&self, reason: &str, spec: &ProcessSpec) -> std::io::Error {
        let message = format!("{reason}: {} {}", spec.program, spec.args.join(" "));
        self.unsupported.lock().unwrap().push(message.clone());
        std::io::Error::other(message)
    }

    /// The commands the fake did not know how to answer or refused.
    pub fn unsupported(&self) -> Vec<String> {
        self.unsupported.lock().unwrap().clone()
    }

    fn execute(&self, cwd: &Path, args: &[String]) -> Reply {
        let reply = self.state.lock().unwrap().run(cwd, args);
        if reply.stderr.starts_with(constants::UNSUPPORTED) {
            self.unsupported.lock().unwrap().push(reply.stderr.clone());
        }
        reply
    }
}

impl ProcessRunner for FakeGit {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<Output> {
        if spec.program != GIT_PROGRAM {
            return Err(self.refuse(constants::PROGRAM_REFUSED, spec));
        }
        let cwd = spec.cwd.clone().unwrap_or_else(|| PathBuf::from("."));
        let index = spec.envs.iter().find(|(name, _)| *name == INDEX_FILE_ENV);
        match index {
            Some((_, file)) => {
                let reply = self
                    .state
                    .lock()
                    .unwrap()
                    .run_with_index(&cwd, &spec.args, file);
                Ok(Self::output_of(reply))
            }
            None => Ok(self.exec(&cwd, &spec.args)),
        }
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(self.refuse("fake git: unsupported spawn", spec))
    }
}

impl Git for FakeGit {
    fn head(&self, workspace: &Path) -> Option<String> {
        self.run(workspace, &[REV_PARSE, HEAD_REF]).ok()
    }

    fn branch(&self, workspace: &Path) -> Option<String> {
        self.run(workspace, &[REV_PARSE, ABBREV_REF_FLAG, HEAD_REF])
            .ok()
    }

    fn log(
        &self,
        _workspace: &Path,
        _n: usize,
        _since: Option<&str>,
    ) -> anyhow::Result<Vec<Commit>> {
        Ok(Vec::new())
    }

    fn changed(&self, workspace: &Path, base: &str) -> Result<Vec<String>, ToolError> {
        let run = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
            let reply = self.execute(workspace, &args);
            if reply.code == 0 {
                Ok(reply.stdout)
            } else {
                Err(ToolError::Failed {
                    command: format!("git {}", args.join(" ")),
                    stderr: reply.stderr,
                })
            }
        };
        let mut paths: Vec<String> = run(&[DIFF, NAME_ONLY_FLAG, base, PATH_SEPARATOR_ARG])?
            .lines()
            .map(str::to_string)
            .collect();
        paths.extend(
            run(&[STATUS, PORCELAIN_FLAG, constants::FLAG_UNTRACKED_ALL])?
                .lines()
                .filter_map(|line| line.get(3..))
                .map(str::to_string),
        );
        paths.sort();
        paths.dedup();
        Ok(paths)
    }

    fn last_commit_date(&self, _workspace: &Path, _file: &str) -> Option<String> {
        None
    }

    fn is_usable(&self, workspace: &Path) -> bool {
        self.run(workspace, &[REV_PARSE, IS_INSIDE_WORK_TREE_FLAG])
            .is_ok()
    }

    fn worktree_list(&self, workspace: &Path) -> Vec<PathBuf> {
        let listing = self
            .run(workspace, &[WORKTREE, LIST, PORCELAIN_FLAG])
            .unwrap_or_default();
        let root = state::key(workspace);
        listing
            .lines()
            .filter_map(|line| line.strip_prefix(WORKTREE_LINE_PREFIX))
            .map(PathBuf::from)
            .filter(|path| state::key(path) != root)
            .collect()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/fake_git_tests.rs"]
mod tests;
