//! `switch`, `ls-remote`, `ls-files`, `update-index` and cloning, as the checkout verbs use them.

use std::path::Path;

use aidp_core::models::constants::git::{
    DETACH_FLAG, FORCE_FLAG, HEAD_REF, LOCAL_REF_PREFIX, ORIGIN_REMOTE, SKIP_WORKTREE_FLAG,
};
use aidp_util::names::GIT_DIR;

use super::commands::{fail, lines, ok, Call, Reply};
use super::state::{key, scan, write_files, Context, Files, Head, Repo, State, Tree};
use crate::models::constants::fake_git::*;

impl State {
    /// A clone of the repository at `source` into `target`, on the branch `source` is on.
    pub fn clone_repo(&mut self, source: &Path, target: &Path) {
        let source = key(source);
        let branch = match &self.trees[&source].head {
            Head::Branch(name) => name.clone(),
            Head::Detached(_) => return,
        };
        let refs = self.repos[&source].refs.clone();
        let mut repo = Repo::default();
        for (name, id) in &refs {
            if let Some(head) = name.strip_prefix(LOCAL_REF_PREFIX) {
                repo.refs.insert(
                    format!("{REMOTES_PREFIX}{ORIGIN_REMOTE}/{head}"),
                    id.clone(),
                );
            }
        }
        let id = refs[&format!("{LOCAL_REF_PREFIX}{branch}")].clone();
        repo.refs
            .insert(format!("{LOCAL_REF_PREFIX}{branch}"), id.clone());
        repo.remotes.insert(ORIGIN_REMOTE.to_string(), source);
        repo.remote_heads
            .insert(ORIGIN_REMOTE.to_string(), branch.clone());
        let files = self.files_of(&id);
        let _ = std::fs::create_dir_all(target.join(GIT_DIR));
        write_files(target, &Files::new(), &files);
        let target = key(target);
        self.repos.insert(target.clone(), repo);
        self.trees.insert(
            target.clone(),
            Tree {
                repo: target,
                head: Head::Branch(branch),
                index: files,
            },
        );
    }

    pub(super) fn switch(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(tree_path) = context.tree.clone() else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let positional = call.positional();
        let created = call.after("-c");
        let detach = call.has(DETACH_FLAG);
        let force = call.has(FORCE_FLAG);
        let target = match created {
            Some(_) => positional.get(1).copied().unwrap_or(HEAD_REF),
            None => positional.first().copied().unwrap_or(HEAD_REF),
        };
        let local = format!("{LOCAL_REF_PREFIX}{target}");
        let remote = format!("{REMOTES_PREFIX}{ORIGIN_REMOTE}/{target}");
        let Some(repo) = self.repos.get(&context.repo) else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let tracked = (created.is_none() && !detach && !repo.refs.contains_key(&local))
            .then(|| repo.refs.get(&remote).cloned())
            .flatten();
        let Some(commit) = tracked.clone().or_else(|| self.resolve(context, target)) else {
            return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {target}"));
        };
        let held = self.trees.iter().any(|(path, tree)| {
            *path != tree_path
                && tree.repo == context.repo
                && matches!(&tree.head, Head::Branch(name) if name == target)
        });
        if created.is_none() && !detach && held {
            return fail(EXIT_FATAL, format!("{BRANCH_HELD}: {target}"));
        }
        let current = self
            .head_id(&self.trees[&tree_path])
            .map(|id| self.files_of(&id))
            .unwrap_or_default();
        let next = self.files_of(&commit);
        let index = self.trees[&tree_path].index.clone();
        let disk = scan(&tree_path);
        let overwritten: Vec<String> = next
            .iter()
            .filter(|(path, bytes)| {
                !index.contains_key(*path) && disk.get(*path).is_some_and(|d| d != *bytes)
            })
            .map(|(path, _)| format!("\t{path}"))
            .collect();
        if !overwritten.is_empty() {
            return fail(
                EXIT_FAILED,
                format!("error: The following untracked working tree files would be overwritten by checkout:\n{}\nAborting\n", overwritten.join("\n")),
            );
        }
        let lost = current.keys().chain(next.keys()).any(|path| {
            current.get(path) != next.get(path)
                && index.contains_key(path)
                && disk.get(path) != current.get(path)
        });
        if lost && !force {
            return fail(
                EXIT_FAILED,
                "error: Your local changes to the following files would be overwritten by checkout",
            );
        }
        for path in index.keys().filter(|path| !next.contains_key(*path)) {
            let _ = std::fs::remove_file(tree_path.join(path));
        }
        let changed: Files = next
            .iter()
            .filter(|(path, bytes)| force || current.get(*path) != Some(*bytes))
            .map(|(path, bytes)| (path.clone(), bytes.clone()))
            .collect();
        write_files(&tree_path, &Files::new(), &changed);
        let head = match created {
            _ if detach => Head::Detached(commit.clone()),
            Some(name) => Head::Branch(name.to_string()),
            None => Head::Branch(target.to_string()),
        };
        if let Head::Branch(name) = &head {
            if created.is_some() || tracked.is_some() {
                if let Some(repo) = self.repos.get_mut(&context.repo) {
                    repo.refs
                        .insert(format!("{LOCAL_REF_PREFIX}{name}"), commit);
                }
            }
        }
        if let Some(tree) = self.trees.get_mut(&tree_path) {
            tree.head = head;
            tree.index = next;
        }
        ok("")
    }

    pub(super) fn ls_remote(&self, call: &Call<'_>, context: &Context) -> Reply {
        let positional = call.positional();
        let source = positional.first().and_then(|remote| {
            let url = self.repos.get(&context.repo)?.remotes.get(*remote)?;
            self.repos.get(url)
        });
        let Some(source) = source else {
            return fail(EXIT_FATAL, NO_SUCH_REMOTE);
        };
        lines(source.refs.iter().filter_map(|(name, id)| {
            let head = name.strip_prefix(LOCAL_REF_PREFIX)?;
            positional
                .get(1)
                .is_none_or(|wanted| *wanted == head)
                .then(|| format!("{id}\t{name}"))
        }))
    }

    pub(super) fn update_index(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let (Some(path), Some(name)) = (&context.tree, call.positional().last().copied()) else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        if !self.trees[path].index.contains_key(name) {
            return fail(EXIT_FATAL, MISSING_PATH);
        }
        if call.has(SKIP_WORKTREE_FLAG) {
            self.skipped.insert(path.join(name));
        } else {
            self.skipped.remove(&path.join(name));
        }
        ok("")
    }
}
