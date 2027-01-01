//! The git commands the production code and its tests run, answered from the in-memory state.

use std::path::{Path, PathBuf};

use aidp_core::models::constants::git::{
    ABBREV_REF_FLAG, ADD, BINARY_FLAG, CACHED_FLAG, CAT_FILE, CHECKOUT, CHECK_FLAG,
    CHECK_REF_FORMAT, CONFIG_FLAG, COUNT_FLAG, DELETE_FORCE_FLAG, DETACH_FLAG, DIFF, EXISTS_FLAG,
    FETCH, FF_ONLY_FLAG, FORCE_FLAG, FOR_EACH_REF, GIT_DIR_FLAG, HARD_FLAG, HEAD_REF,
    IS_INSIDE_WORK_TREE_FLAG, LIST, LOCAL_REF_PREFIX, LOG, LS_FILES, LS_REMOTE, MERGE, MERGE_BASE,
    MESSAGE_FLAG, NAME_ONLY_FLAG, NAME_STATUS_FLAG, ORIGIN_REMOTE, PATH_SEPARATOR_ARG, PRUNE,
    QUIET_FLAG, REVISION_PATH_SEPARATOR, REV_LIST, REV_PARSE, SHORT_FLAG, SHOW_REF,
    SHOW_TOPLEVEL_FLAG, STATUS, SWITCH, SYMBOLIC_REF, UNTRACKED_ALL_FLAG, UPDATE_INDEX, UPDATE_REF,
    USER_EMAIL_KEY, WORKTREE, WORKTREE_LINE_PREFIX,
};
use aidp_util::names::GIT_DIR;

use super::merge;
use super::state::{
    ignored, key, matches_paths, scan, write_files, Context, Files, Head, Repo, State, Tree,
};
use crate::models::constants::fake_git::*;

pub struct Reply {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub(super) fn ok(stdout: impl Into<String>) -> Reply {
    Reply {
        code: EXIT_OK,
        stdout: stdout.into(),
        stderr: String::new(),
    }
}

pub(super) fn fail(code: i32, message: impl Into<String>) -> Reply {
    Reply {
        code,
        stdout: String::new(),
        stderr: message.into(),
    }
}

pub(super) fn lines(items: impl IntoIterator<Item = String>) -> Reply {
    let text: Vec<String> = items.into_iter().collect();
    ok(if text.is_empty() {
        String::new()
    } else {
        format!("{}\n", text.join("\n"))
    })
}

pub(super) struct Call<'a> {
    pub(super) cwd: PathBuf,
    pub(super) args: Vec<&'a str>,
}

impl Call<'_> {
    pub(super) fn has(&self, flag: &str) -> bool {
        self.args.contains(&flag)
    }

    pub(super) fn positional(&self) -> Vec<&str> {
        let end = self
            .args
            .iter()
            .position(|arg| *arg == PATH_SEPARATOR_ARG)
            .unwrap_or(self.args.len());
        self.args[1..end]
            .iter()
            .copied()
            .filter(|arg| !arg.starts_with('-'))
            .collect()
    }

    pub(super) fn paths(&self) -> Vec<String> {
        match self.args.iter().position(|arg| *arg == PATH_SEPARATOR_ARG) {
            Some(index) => self.args[index + 1..]
                .iter()
                .map(|path| path.to_string())
                .collect(),
            None => Vec::new(),
        }
    }

    pub(super) fn after(&self, flag: &str) -> Option<&str> {
        let index = self.args.iter().position(|arg| *arg == flag)?;
        self.args.get(index + 1).copied()
    }
}

impl State {
    pub fn run(&mut self, cwd: &Path, arguments: &[String]) -> Reply {
        let mut directory = cwd.to_path_buf();
        let mut rest: &[String] = arguments;
        while let Some(flag) = rest.first() {
            match (flag.as_str(), rest.get(1)) {
                (GIT_DIR_FLAG, Some(path)) => directory = PathBuf::from(path),
                (CONFIG_FLAG, Some(_)) => {}
                _ => break,
            }
            rest = &rest[2..];
        }
        let Some(command) = rest.first() else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        let call = Call {
            cwd: directory,
            args: rest.iter().map(String::as_str).collect(),
        };
        match command.as_str() {
            CMD_CONFIG if call.args.last() == Some(&USER_EMAIL_KEY) => {
                ok(format!("{AUTHOR_EMAIL}\n"))
            }
            CMD_CONFIG if call.args.get(1) == Some(&"--add") => self.config_add(&call),
            CMD_CONFIG | "maintenance" => ok(""),
            "remote" => self.remote(&call),
            CHECK_REF_FORMAT => check_ref_format(&call),
            other => match self.locate(&call.cwd) {
                None => fail(EXIT_FATAL, NOT_A_REPOSITORY),
                Some(context) => self.dispatch(other, &call, &context),
            },
        }
    }

    fn dispatch(&mut self, command: &str, call: &Call<'_>, context: &Context) -> Reply {
        match command {
            REV_PARSE => self.rev_parse(call, context),
            STATUS => self.status(call, context),
            DIFF => self.diff(call, context),
            CAT_FILE => self.cat_file(call, context),
            LOG => self.log(call, context),
            MERGE_BASE => self.merge_base_command(call, context),
            REV_LIST => self.rev_list(call, context),
            "merge-tree" => self.merge_tree(call, context),
            FETCH => self.fetch(call, context),
            WORKTREE => self.worktree(call, context),
            SHOW_REF => self.show_ref(call, context),
            SYMBOLIC_REF => self.symbolic_ref(call, context),
            "branch" => self.branch(call, context),
            "reset" => self.reset(call, context),
            CHECKOUT => self.checkout(call, context),
            ADD => self.add(call, context),
            "rm" => self.remove_from_index(call, context),
            LS_FILES => self.ls_files(call, context),
            "ls-tree" => self.ls_tree(call, context),
            "read-tree" => self.read_tree(call, context),
            "write-tree" => self.write_tree(context),
            "commit-tree" => self.commit_tree(call, context),
            UPDATE_REF => self.update_ref(call, context),
            FOR_EACH_REF => self.for_each_ref(call, context),
            "restore" => self.restore(call, context),
            "commit" => self.commit(call, context),
            MERGE => self.merge_command(call, context),
            "pull" => self.pull(call, context),
            "push" => self.push(call, context),
            "apply" => self.apply(call, context),
            CMD_SHOW => self.show(call, context),
            SWITCH => self.switch(call, context),
            LS_REMOTE => self.ls_remote(call, context),
            UPDATE_INDEX => self.update_index(call, context),
            _ => fail(
                EXIT_FATAL,
                format!("{UNSUPPORTED}: {}", call.args.join(" ")),
            ),
        }
    }

    fn config_add(&mut self, call: &Call<'_>) -> Reply {
        let (Some(name), Some(value)) = (call.args.get(2), call.args.get(3)) else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        if let Some(context) = self.locate(&call.cwd) {
            self.merge_heads
                .entry((context.repo, name.to_string()))
                .or_default()
                .push(value.to_string());
        }
        ok("")
    }

    /// Only the refusal of a branch with several merge heads; any other `pull` is unsupported.
    fn pull(&self, call: &Call<'_>, context: &Context) -> Reply {
        let head = context
            .tree
            .as_ref()
            .and_then(|path| self.trees.get(path))
            .map(|tree| &tree.head);
        if let Some(Head::Branch(branch)) = head {
            let name = format!("branch.{branch}.merge");
            let heads = self.merge_heads.get(&(context.repo.clone(), name));
            if heads.is_some_and(|heads| heads.len() > 1) {
                return fail(EXIT_FATAL, SEVERAL_MERGE_HEADS);
            }
        }
        fail(
            EXIT_FATAL,
            format!("{UNSUPPORTED}: {}", call.args.join(" ")),
        )
    }

    fn remote(&mut self, call: &Call<'_>) -> Reply {
        let Some(context) = self.locate(&call.cwd) else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let positional = call.positional();
        let repo = self.repos.get_mut(&context.repo);
        match (
            positional.first().copied(),
            positional.get(1),
            positional.get(2),
            repo,
        ) {
            (Some("set-url" | ADD), Some(name), Some(url), Some(repo)) => {
                repo.remotes.insert(name.to_string(), key(Path::new(url)));
                ok("")
            }
            (Some("get-url"), Some(name), _, Some(repo)) => match repo.remotes.get(*name) {
                Some(url) => ok(format!("{}\n", url.display())),
                None => fail(EXIT_FATAL, format!("{NO_SUCH_REMOTE}: {name}")),
            },
            _ => fail(
                EXIT_FATAL,
                format!("{UNSUPPORTED}: {}", call.args.join(" ")),
            ),
        }
    }

    fn rev_parse(&self, call: &Call<'_>, context: &Context) -> Reply {
        let tree = context.tree.as_ref().and_then(|path| self.trees.get(path));
        if call.has(IS_INSIDE_WORK_TREE_FLAG) {
            return if tree.is_some() {
                ok("true\n")
            } else {
                ok("false\n")
            };
        }
        if call.has("--git-dir") && call.has("--git-common-dir") {
            let common = context.repo.join(GIT_DIR);
            let git_dir = match &context.tree {
                Some(tree) if key(tree) != key(&context.repo) => {
                    let name = tree
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("worktree");
                    common.join("worktrees").join(name)
                }
                _ => common.clone(),
            };
            let mut out = format!("{}\n{}\n", git_dir.display(), common.display());
            if call.has(SHOW_TOPLEVEL_FLAG) {
                if let Some(tree) = &context.tree {
                    out.push_str(&format!("{}\n", tree.display()));
                }
            }
            return ok(out);
        }
        if call.has(SHOW_TOPLEVEL_FLAG) {
            return match &context.tree {
                Some(path) => ok(format!("{}\n", path.display())),
                None => fail(EXIT_FATAL, NOT_A_REPOSITORY),
            };
        }
        if call.has(ABBREV_REF_FLAG) {
            return match tree.map(|tree| &tree.head) {
                Some(Head::Branch(name)) => ok(format!("{name}\n")),
                Some(Head::Detached(_)) => ok(format!("{HEAD_REF}\n")),
                None => fail(EXIT_FATAL, NOT_A_REPOSITORY),
            };
        }
        let quiet = call.has(QUIET_FLAG);
        let Some(spec) = call.positional().last().copied() else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        match self.resolve(context, spec) {
            Some(id) => ok(format!("{id}\n")),
            None if quiet => fail(EXIT_FAILED, ""),
            None => fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {spec}")),
        }
    }

    fn status(&self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(tree) = &context.tree else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let all = call.has(FLAG_UNTRACKED_ALL) || call.has(UNTRACKED_ALL_FLAG);
        let mut entries = self.status_lines(tree, &call.paths(), all);
        if call.has("-uno") {
            entries.retain(|entry| !entry.starts_with(STATUS_UNTRACKED));
        }
        if call.has(FLAG_NUL) {
            self.join_renames(tree, &mut entries);
            return ok(entries
                .iter()
                .map(|entry| format!("{entry}\0"))
                .collect::<String>());
        }
        lines(entries)
    }

    /// A staged deletion and a staged addition of the same bytes become one `-z` rename entry.
    fn join_renames(&self, tree_path: &Path, entries: &mut Vec<String>) {
        let Some(tree) = self.trees.get(tree_path) else {
            return;
        };
        let committed = self
            .head_id(tree)
            .map(|id| self.files_of(&id))
            .unwrap_or_default();
        let added = format!("{STATUS_ADDED}{STATUS_CLEAN} ");
        let deleted = format!("{STATUS_DELETED}{STATUS_CLEAN} ");
        for position in 0..entries.len() {
            let Some(path) = entries[position].strip_prefix(&added) else {
                continue;
            };
            let source = entries.iter().enumerate().find_map(|(index, entry)| {
                let old = entry.strip_prefix(&deleted)?;
                (committed.get(old) == tree.index.get(path)).then(|| (index, old.to_string()))
            });
            if let Some((index, old)) = source {
                entries[position] = format!("R{STATUS_CLEAN} {path}\0{old}");
                entries[index].clear();
            }
        }
        entries.retain(|entry| !entry.is_empty());
    }

    fn diff(&self, call: &Call<'_>, context: &Context) -> Reply {
        let revisions = call.positional();
        let filters = call.paths();
        let resolve = |spec: &str| self.resolve(context, spec).map(|id| self.files_of(&id));
        let (left, right) = match (revisions.first(), revisions.get(1)) {
            (Some(first), Some(second)) => (resolve(first), resolve(second)),
            (Some(first), None) if call.has(CACHED_FLAG) => {
                let tree = context.tree.as_ref().and_then(|path| self.trees.get(path));
                (resolve(first), tree.map(|tree| tree.index.clone()))
            }
            (Some(first), None) => {
                let disk = context.tree.as_ref().map(|path| {
                    let tracked = self.trees.get(path).map(|tree| tree.index.clone());
                    let mut files = scan(path);
                    files.retain(|name, _| tracked.as_ref().is_some_and(|t| t.contains_key(name)));
                    files
                });
                (resolve(first), disk)
            }
            _ if call.has(QUIET_FLAG) || call.has(NAME_ONLY_FLAG) => {
                let Some(path) = &context.tree else {
                    return fail(EXIT_FATAL, NOT_A_REPOSITORY);
                };
                (Some(self.trees[path].index.clone()), Some(scan(path)))
            }
            _ => return fail(EXIT_FATAL, UNSUPPORTED),
        };
        let (Some(left), Some(right)) = (left, right) else {
            return fail(EXIT_FATAL, UNKNOWN_REVISION);
        };
        let mut changed = State::paths_changed(&left, &right, &filters);
        if revisions.is_empty() && call.has(NAME_ONLY_FLAG) {
            changed.retain(|path| left.contains_key(path));
        }
        if call.has("--ignore-cr-at-eol") {
            let text = |bytes: Option<&Vec<u8>>| {
                bytes.map(|bytes| String::from_utf8_lossy(bytes).replace("\r\n", "\n"))
            };
            changed.retain(|path| text(left.get(path)) != text(right.get(path)));
        }
        if call.has(QUIET_FLAG) {
            let differs = if revisions.is_empty() {
                changed.iter().any(|path| right.contains_key(path))
            } else {
                !changed.is_empty()
            };
            return if differs {
                fail(EXIT_FAILED, "")
            } else {
                ok("")
            };
        }
        if call.has(BINARY_FLAG) {
            return ok(changed
                .iter()
                .map(|path| file_patch(path, left.get(path), right.get(path)))
                .collect::<String>());
        }
        if call.has(NAME_ONLY_FLAG) {
            if call.has(FLAG_NUL) {
                return ok(changed
                    .iter()
                    .map(|path| format!("{path}\0"))
                    .collect::<String>());
            }
            return lines(changed);
        }
        if call.has(NAME_STATUS_FLAG) {
            let nul = call.has(FLAG_NUL);
            let rows = changed.into_iter().map(|path| {
                let code = match (left.contains_key(&path), right.contains_key(&path)) {
                    (false, _) => STATUS_ADDED,
                    (_, false) => STATUS_DELETED,
                    _ => STATUS_MODIFIED,
                };
                let separator = if nul { '\0' } else { '\t' };
                format!("{code}{separator}{path}")
            });
            if nul {
                return ok(rows.map(|row| format!("{row}\0")).collect::<String>());
            }
            return lines(rows);
        }
        if call.has("--numstat") {
            let rows = changed.into_iter().map(|path| {
                let (added, removed) = line_delta(left.get(&path), right.get(&path));
                format!("{added}\t{removed}\t{path}")
            });
            if call.has(FLAG_NUL) {
                return ok(rows.map(|row| format!("{row}\0")).collect::<String>());
            }
            return lines(rows);
        }
        if call.has("--stat") {
            return lines(changed.into_iter().map(|path| {
                let (added, removed) = line_delta(left.get(&path), right.get(&path));
                format!(
                    " {path} | {} {}{}",
                    added + removed,
                    "+".repeat(added),
                    "-".repeat(removed)
                )
            }));
        }
        ok(changed
            .iter()
            .map(|path| file_patch(path, left.get(path), right.get(path)))
            .collect::<String>())
    }

    /// Runs `args` against the index stored under `file` instead of the worktree's own.
    pub fn run_with_index(&mut self, cwd: &Path, args: &[String], file: &str) -> Reply {
        let Some(tree) = self.locate(cwd).and_then(|context| context.tree) else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let alternate = self.alternates.remove(file).unwrap_or_default();
        let real = self
            .trees
            .get_mut(&tree)
            .map(|found| std::mem::replace(&mut found.index, alternate));
        let reply = self.run(cwd, args);
        if let (Some(found), Some(real)) = (self.trees.get_mut(&tree), real) {
            let written = std::mem::replace(&mut found.index, real);
            self.alternates.insert(file.to_string(), written);
        }
        reply
    }

    fn ls_files(&self, call: &Call<'_>, context: &Context) -> Reply {
        let Some((root, tree)) = context
            .tree
            .as_ref()
            .and_then(|path| Some((path, self.trees.get(path)?)))
        else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let others = call.has("--others") || call.has("-o");
        let cached = call.has(CACHED_FLAG) || !others;
        let filters = call.paths();
        let mut names = std::collections::BTreeSet::new();
        if cached {
            names.extend(tree.index.keys().cloned());
        }
        if others {
            names.extend(
                scan(root)
                    .into_keys()
                    .filter(|name| !tree.index.contains_key(name) && !ignored(root, name)),
            );
        }
        let end = if call.has(FLAG_NUL) { '\0' } else { '\n' };
        ok(names
            .iter()
            .filter(|name| matches_paths(name, &filters))
            .map(
                |name| match (call.has("-v"), self.skipped.contains(&root.join(name))) {
                    (false, _) => format!("{name}{end}"),
                    (true, true) => format!("S {name}{end}"),
                    (true, false) => format!("H {name}{end}"),
                },
            )
            .collect::<String>())
    }

    fn ls_tree(&self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(id) = call
            .positional()
            .first()
            .and_then(|spec| self.resolve(context, spec))
        else {
            return fail(EXIT_FATAL, UNKNOWN_REVISION);
        };
        let end = if call.has(FLAG_NUL) { '\0' } else { '\n' };
        ok(self
            .files_of(&id)
            .keys()
            .map(|name| format!("{name}{end}"))
            .collect::<String>())
    }

    fn read_tree(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(id) = call
            .positional()
            .first()
            .and_then(|spec| self.resolve(context, spec))
        else {
            return fail(EXIT_FATAL, UNKNOWN_REVISION);
        };
        let files = self.files_of(&id);
        match context
            .tree
            .as_ref()
            .and_then(|path| self.trees.get_mut(path))
        {
            Some(tree) => {
                tree.index = files;
                ok("")
            }
            None => fail(EXIT_FATAL, NOT_A_REPOSITORY),
        }
    }

    fn write_tree(&mut self, context: &Context) -> Reply {
        let Some(index) = context
            .tree
            .as_ref()
            .and_then(|path| self.trees.get(path))
            .map(|tree| tree.index.clone())
        else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        ok(format!(
            "{}
",
            self.make_commit(Vec::new(), "tree", index)
        ))
    }

    fn commit_tree(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(tree) = call
            .args
            .get(1)
            .and_then(|spec| self.resolve(context, spec))
        else {
            return fail(EXIT_FATAL, UNKNOWN_REVISION);
        };
        let parents = call
            .after("-p")
            .and_then(|spec| self.resolve(context, spec))
            .into_iter()
            .collect();
        let message = call.after(MESSAGE_FLAG).unwrap_or_default();
        let files = self.files_of(&tree);
        ok(format!(
            "{}
",
            self.make_commit(parents, message, files)
        ))
    }

    fn update_ref(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let positional = call.positional();
        let Some(name) = positional.first().map(|name| name.to_string()) else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        let target = positional
            .get(1)
            .and_then(|spec| self.resolve(context, spec));
        let delete = call.has(FLAG_DELETE);
        let Some(repo) = self.repos.get_mut(&context.repo) else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        match target {
            _ if delete => {
                repo.refs.remove(&name);
                ok("")
            }
            Some(id) => {
                repo.refs.insert(name, id);
                ok("")
            }
            None => fail(EXIT_FATAL, UNKNOWN_REVISION),
        }
    }

    fn for_each_ref(&self, call: &Call<'_>, context: &Context) -> Reply {
        let format = call
            .args
            .iter()
            .find_map(|arg| arg.strip_prefix(FORMAT_PREFIX))
            .unwrap_or("%(objectname) commit%09%(refname)");
        let patterns = call.positional();
        let Some(repo) = self.repos.get(&context.repo) else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        lines(
            repo.refs
                .iter()
                .filter(|(name, _)| {
                    patterns.is_empty()
                        || patterns.iter().any(|pattern| {
                            let pattern = pattern.trim_end_matches('/');
                            name.as_str() == pattern || name.starts_with(&format!("{pattern}/"))
                        })
                })
                .map(|(name, id)| {
                    let subject = self
                        .commits
                        .get(id)
                        .and_then(|commit| commit.message.lines().next())
                        .unwrap_or_default();
                    let short = name
                        .strip_prefix(LOCAL_REF_PREFIX)
                        .or_else(|| name.strip_prefix(REMOTES_PREFIX))
                        .unwrap_or(name);
                    format
                        .replace("%(refname:short)", short)
                        .replace("%(refname)", name)
                        .replace("%(objectname)", id)
                        .replace("%(creatordate:iso-strict)", COMMIT_TIMESTAMP)
                        .replace("%(contents:subject)", subject)
                        .replace("%09", "	")
                }),
        )
    }

    /// `restore --source=<sha> --staged --worktree -- .`: index and tracked files become the source.
    fn restore(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let source = call
            .args
            .iter()
            .find_map(|arg| arg.strip_prefix("--source="))
            .and_then(|spec| self.resolve(context, spec));
        let (Some(id), Some(tree)) = (source, context.tree.clone()) else {
            return fail(EXIT_FATAL, UNKNOWN_REVISION);
        };
        let files = self.files_of(&id);
        self.checkout_files(&tree, &files);
        ok("")
    }

    fn cat_file(&self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(spec) = call.positional().last().copied() else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        if call.has(EXISTS_FLAG) && !spec.contains(REVISION_PATH_SEPARATOR) {
            let revision = spec.strip_suffix("^{commit}").unwrap_or(spec);
            return match self.resolve(context, revision) {
                Some(_) => ok(""),
                None => fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {spec}")),
            };
        }
        match self.blob(context, spec) {
            None => fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {spec}")),
            Some(bytes) if call.has("-s") => ok(format!("{}\n", bytes.len())),
            Some(_) if call.has(EXISTS_FLAG) => ok(""),
            Some(bytes) => ok(String::from_utf8_lossy(&bytes).into_owned()),
        }
    }

    fn log(&self, call: &Call<'_>, context: &Context) -> Reply {
        let format = call
            .args
            .iter()
            .find_map(|arg| arg.strip_prefix(FORMAT_PREFIX))
            .unwrap_or("%H %s");
        let limit = call
            .args
            .iter()
            .find_map(|arg| arg.strip_prefix("-n"))
            .and_then(|count| count.parse::<usize>().ok())
            .or_else(|| call.has("-1").then_some(1));
        let spec = call
            .positional()
            .into_iter()
            .find(|arg| !arg.is_empty() && !arg.starts_with(EXCLUDE_PREFIX))
            .map(str::to_string)
            .unwrap_or_else(|| HEAD_REF.to_string());
        let Some(mut ids) = self.range(&spec, context, call.has("--first-parent")) else {
            return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {spec}"));
        };
        for excluded in call
            .positional()
            .into_iter()
            .filter_map(|arg| arg.strip_prefix(EXCLUDE_PREFIX))
        {
            let Some(base) = self.resolve(context, excluded) else {
                return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {excluded}"));
            };
            let seen = self.ancestors(&base);
            ids.retain(|id| !seen.contains(id));
        }
        let filters = call.paths();
        if !filters.is_empty() {
            ids.retain(|id| {
                let commit = &self.commits[id];
                let before = commit
                    .parents
                    .first()
                    .map(|parent| self.files_of(parent))
                    .unwrap_or_default();
                !State::paths_changed(&before, &commit.files, &filters).is_empty()
            });
        }
        if let Some(limit) = limit {
            ids.truncate(limit);
        }
        if call.has(FLAG_REVERSE) {
            ids.reverse();
        }
        let name_only = call.has(NAME_ONLY_FLAG);
        lines(ids.into_iter().flat_map(|id| {
            let header = format
                .replace("%H", &id)
                .replace("%h", &id[..ABBREVIATION_LENGTH])
                .replace(
                    "%s",
                    self.commits[&id].message.lines().next().unwrap_or_default(),
                )
                .replace(
                    "%n", "
",
                )
                .replace("%cI", COMMIT_TIMESTAMP)
                .replace("%ae", AUTHOR_EMAIL)
                .replace("%ce", AUTHOR_EMAIL)
                .replace("%cn", "t")
                .replace("%x09", "\t")
                .replace("%aI", COMMIT_TIMESTAMP)
                .replace("%x1f", "\u{1f}");
            let mut entry = vec![header];
            if name_only {
                let commit = &self.commits[&id];
                let before = commit
                    .parents
                    .first()
                    .map(|parent| self.files_of(parent))
                    .unwrap_or_default();
                entry.extend(State::paths_changed(&before, &commit.files, &[]));
            }
            entry
        }))
    }

    fn merge_base_command(&self, call: &Call<'_>, context: &Context) -> Reply {
        let positional = call.positional();
        let (Some(first), Some(second)) = (positional.first(), positional.get(1)) else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        let ids = (self.resolve(context, first), self.resolve(context, second));
        match ids {
            (Some(left), Some(right)) => match self.merge_base(&left, &right) {
                Some(base) if call.has("--is-ancestor") => {
                    if base == left {
                        ok("")
                    } else {
                        fail(EXIT_FAILED, "")
                    }
                }
                Some(base) => ok(format!("{base}\n")),
                None => fail(EXIT_FAILED, ""),
            },
            _ => fail(EXIT_FATAL, UNKNOWN_REVISION),
        }
    }

    fn rev_list(&self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(spec) = call.positional().last().copied() else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        let Some(mut ids) = self.range(spec, context, false) else {
            return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {spec}"));
        };
        if call.has("--no-merges") {
            ids.retain(|id| self.commits[id].parents.len() < 2);
        }
        if call.has(COUNT_FLAG) {
            return ok(format!("{}\n", ids.len()));
        }
        if call.has(FLAG_REVERSE) {
            ids.reverse();
        }
        lines(ids)
    }

    fn merge_tree(&self, call: &Call<'_>, context: &Context) -> Reply {
        let positional = call.positional();
        let (Some(first), Some(second)) = (positional.first(), positional.get(1)) else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        let (Some(ours), Some(theirs)) =
            (self.resolve(context, first), self.resolve(context, second))
        else {
            return fail(EXIT_FATAL, UNKNOWN_REVISION);
        };
        let base = self
            .merge_base(&ours, &theirs)
            .map(|id| self.files_of(&id))
            .unwrap_or_default();
        let (_, conflicts) =
            merge::three_way(&base, &self.files_of(&ours), &self.files_of(&theirs));
        let tree = "0".repeat(ID_LENGTH);
        if conflicts.is_empty() {
            return ok(format!("{tree}\n"));
        }
        Reply {
            code: EXIT_FAILED,
            stdout: format!("{tree}\n{}\n\n", conflicts.join("\n")),
            stderr: String::new(),
        }
    }

    fn fetch(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let positional = call.positional();
        let remote = positional
            .first()
            .copied()
            .unwrap_or(ORIGIN_REMOTE)
            .to_string();
        let Some(source) = self
            .repos
            .get(&context.repo)
            .and_then(|repo| repo.remotes.get(&remote))
            .cloned()
        else {
            return fail(EXIT_FATAL, format!("{NO_SUCH_REMOTE}: {remote}"));
        };
        let Some(remote_refs) = self.repos.get(&source).map(|repo| repo.refs.clone()) else {
            return fail(EXIT_FATAL, format!("{NO_SUCH_REMOTE}: {remote}"));
        };
        let heads = |branch: &str| format!("{LOCAL_REF_PREFIX}{branch}");
        let wanted: Vec<String> = if positional.len() > 1 {
            positional[1..]
                .iter()
                .map(|branch| branch.to_string())
                .collect()
        } else {
            remote_refs
                .keys()
                .filter_map(|name| name.strip_prefix(LOCAL_REF_PREFIX))
                .map(str::to_string)
                .collect()
        };
        if let Some(missing) = wanted
            .iter()
            .find(|branch| !remote_refs.contains_key(&heads(branch)))
        {
            return fail(
                EXIT_FATAL,
                format!("fatal: couldn't find remote ref {missing}"),
            );
        }
        let Some(repo) = self.repos.get_mut(&context.repo) else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        for branch in wanted {
            let id = remote_refs[&heads(&branch)].clone();
            repo.refs
                .insert(format!("{REMOTES_PREFIX}{remote}/{branch}"), id);
        }
        ok("")
    }

    fn worktree(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let positional = call.positional();
        match positional.first().copied() {
            Some(LIST) => self.worktree_list(context),
            Some(ADD) => self.worktree_add(call, context),
            Some("remove") => self.worktree_remove(call, context),
            Some(PRUNE) => {
                self.trees.retain(|path, _| path.join(GIT_DIR).exists());
                ok("")
            }
            _ => fail(
                EXIT_FATAL,
                format!("{UNSUPPORTED}: {}", call.args.join(" ")),
            ),
        }
    }

    fn worktree_list(&self, context: &Context) -> Reply {
        let mut text = String::new();
        let mut entries: Vec<(&PathBuf, &Tree)> = self
            .trees
            .iter()
            .filter(|(_, tree)| tree.repo == context.repo)
            .collect();
        entries.sort_by_key(|(path, _)| **path != context.repo);
        for (path, tree) in entries {
            text.push_str(&format!("{WORKTREE_LINE_PREFIX}{}\n", path.display()));
            text.push_str(&format!(
                "HEAD {}\n",
                self.head_id(tree).unwrap_or_default()
            ));
            match &tree.head {
                Head::Branch(name) => text.push_str(&format!("branch {LOCAL_REF_PREFIX}{name}\n")),
                Head::Detached(_) => text.push_str("detached\n"),
            }
            text.push('\n');
        }
        ok(text)
    }

    /// Whether a worktree of `repo` has `name` checked out; git gives a branch to one worktree only.
    fn branch_held(&self, repo: &Path, name: &str) -> bool {
        self.trees.values().any(|tree| {
            tree.repo == *repo && matches!(&tree.head, Head::Branch(held) if held == name)
        })
    }

    fn worktree_add(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let new_branch = call.after(FLAG_BRANCH_CREATE).map(str::to_string);
        let skip = usize::from(new_branch.is_some());
        let operands: Vec<&str> = call.positional()[1..].iter().copied().skip(skip).collect();
        let Some(path) = operands.first() else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        let start = operands.get(1).copied().unwrap_or(HEAD_REF);
        let detach = call.has(DETACH_FLAG);
        let tracked = (new_branch.is_none() && !detach && self.resolve(context, start).is_none())
            .then(|| self.resolve(context, &format!("{ORIGIN_REMOTE}/{start}")))
            .flatten();
        let new_branch = new_branch.or_else(|| tracked.is_some().then(|| start.to_string()));
        let Some(commit) = tracked.or_else(|| self.resolve(context, start)) else {
            return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {start}"));
        };
        let head = match &new_branch {
            Some(name) => {
                let reference = format!("{LOCAL_REF_PREFIX}{name}");
                let Some(repo) = self.repos.get_mut(&context.repo) else {
                    return fail(EXIT_FATAL, NOT_A_REPOSITORY);
                };
                if repo.refs.contains_key(&reference) {
                    return fail(EXIT_FATAL, format!("{BRANCH_EXISTS}: {name}"));
                }
                repo.refs.insert(reference, commit.clone());
                Head::Branch(name.clone())
            }
            None if !detach && self.has_branch(&context.repo, start) => {
                if self.branch_held(&context.repo, start) {
                    return fail(EXIT_FATAL, format!("{BRANCH_HELD}: {start}"));
                }
                Head::Branch(start.to_string())
            }
            None => Head::Detached(commit.clone()),
        };
        let target = Path::new(path);
        let _ = std::fs::create_dir_all(target);
        let files = self.files_of(&commit);
        write_files(target, &Files::new(), &files);
        let _ = std::fs::write(
            target.join(GIT_DIR),
            format!("gitdir: {}\n", context.repo.display()),
        );
        self.trees.insert(
            key(target),
            Tree {
                repo: context.repo.clone(),
                head,
                index: files,
            },
        );
        ok("")
    }

    fn worktree_remove(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(path) = call.positional().get(1).copied() else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        let wanted = key(Path::new(path));
        let known = self
            .trees
            .get(&wanted)
            .is_some_and(|tree| tree.repo == context.repo);
        if !known {
            return fail(EXIT_FATAL, format!("{NOT_A_REPOSITORY}: {path}"));
        }
        let forced = call.has(FORCE_FLAG) || call.has(FLAG_FORCE_SHORT);
        if !forced && !self.status_lines(&wanted, &[], false).is_empty() {
            return fail(
                EXIT_FATAL,
                "fatal: contains modified or untracked files, use --force to delete it",
            );
        }
        self.trees.remove(&wanted);
        let _ = std::fs::remove_dir_all(path);
        ok("")
    }

    fn show_ref(&self, call: &Call<'_>, context: &Context) -> Reply {
        let reference = call.positional().last().copied().unwrap_or_default();
        let found = self
            .repos
            .get(&context.repo)
            .is_some_and(|repo| repo.refs.contains_key(reference));
        if found {
            ok("")
        } else {
            fail(EXIT_FAILED, "")
        }
    }

    fn symbolic_ref(&self, call: &Call<'_>, context: &Context) -> Reply {
        let reference = call.positional().last().copied().unwrap_or_default();
        let repo = self.repos.get(&context.repo);
        let target = reference
            .strip_prefix(REMOTES_PREFIX)
            .and_then(|rest| rest.strip_suffix("/HEAD"))
            .and_then(|remote| {
                repo?
                    .remote_heads
                    .get(remote)
                    .map(|branch| (remote, branch))
            });
        match target {
            Some((remote, branch)) if call.has(SHORT_FLAG) => ok(format!("{remote}/{branch}\n")),
            Some((remote, branch)) => ok(format!("{REMOTES_PREFIX}{remote}/{branch}\n")),
            None => fail(EXIT_FAILED, ""),
        }
    }

    fn branch(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let positional = call.positional();
        if call.has(DELETE_FORCE_FLAG) || call.has(FLAG_DELETE) {
            let reference = format!(
                "{LOCAL_REF_PREFIX}{}",
                positional.first().copied().unwrap_or_default()
            );
            let removed = self
                .repos
                .get_mut(&context.repo)
                .and_then(|repo| repo.refs.remove(&reference));
            return match removed {
                Some(_) => ok(""),
                None => fail(EXIT_FAILED, format!("{UNKNOWN_REVISION} {reference}")),
            };
        }
        if call.has("--show-current") {
            let head = context.tree.as_ref().and_then(|path| self.trees.get(path));
            return lines(head.and_then(|tree| match &tree.head {
                Head::Branch(name) => Some(name.clone()),
                Head::Detached(_) => None,
            }));
        }
        if call.has("--list") || positional.is_empty() {
            let current = context
                .tree
                .as_ref()
                .and_then(|path| self.trees.get(path))
                .and_then(|tree| match &tree.head {
                    Head::Branch(name) => Some(name.clone()),
                    Head::Detached(_) => None,
                });
            let names = self.repos.get(&context.repo).map(|repo| {
                repo.refs
                    .keys()
                    .filter_map(|name| name.strip_prefix(LOCAL_REF_PREFIX))
                    .filter(|name| positional.first().is_none_or(|wanted| wanted == name))
                    .map(|name| {
                        let marker = if current.as_deref() == Some(name) {
                            "*"
                        } else {
                            " "
                        };
                        format!("{marker} {name}")
                    })
                    .collect::<Vec<String>>()
            });
            return lines(names.unwrap_or_default());
        }
        let name = positional[0];
        let start = positional.get(1).copied().unwrap_or(HEAD_REF);
        let Some(commit) = self.resolve(context, start) else {
            return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {start}"));
        };
        let forced = call.has(FLAG_FORCE_SHORT) || call.has(FORCE_FLAG);
        if forced && self.branch_held(&context.repo, name) {
            return fail(EXIT_FATAL, format!("{BRANCH_HELD}: {name}"));
        }
        let Some(repo) = self.repos.get_mut(&context.repo) else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let reference = format!("{LOCAL_REF_PREFIX}{name}");
        if !forced && repo.refs.contains_key(&reference) {
            return fail(EXIT_FATAL, format!("{BRANCH_EXISTS}: {name}"));
        }
        repo.refs.insert(reference, commit);
        ok("")
    }

    fn has_branch(&self, repo: &Path, name: &str) -> bool {
        let reference = format!("{LOCAL_REF_PREFIX}{name}");
        self.repos
            .get(repo)
            .is_some_and(|repo| repo.refs.contains_key(&reference))
    }

    fn move_head(&mut self, tree_path: &Path, commit: &str) {
        let Some(tree) = self.trees.get_mut(tree_path) else {
            return;
        };
        match tree.head.clone() {
            Head::Branch(name) => {
                if let Some(repo) = self.repos.get_mut(&tree.repo) {
                    repo.refs
                        .insert(format!("{LOCAL_REF_PREFIX}{name}"), commit.to_string());
                }
            }
            Head::Detached(_) => tree.head = Head::Detached(commit.to_string()),
        }
    }

    fn checkout_files(&mut self, tree_path: &Path, files: &Files) {
        let tracked = self
            .trees
            .get(tree_path)
            .map(|tree| tree.index.clone())
            .unwrap_or_default();
        write_files(tree_path, &tracked, files);
        if let Some(tree) = self.trees.get_mut(tree_path) {
            tree.index = files.clone();
        }
    }

    fn reset(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(tree_path) = context.tree.clone() else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        if !call.has(HARD_FLAG) {
            return fail(
                EXIT_FATAL,
                format!("{UNSUPPORTED}: {}", call.args.join(" ")),
            );
        }
        let spec = call.positional().last().copied().unwrap_or(HEAD_REF);
        let Some(commit) = self.resolve(context, spec) else {
            return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {spec}"));
        };
        self.move_head(&tree_path, &commit);
        let stale = self
            .trees
            .get(&tree_path)
            .map(|tree| tree.index.clone())
            .unwrap_or_default();
        let files = self.files_of(&commit);
        write_files(&tree_path, &stale, &files);
        if let Some(tree) = self.trees.get_mut(&tree_path) {
            tree.index = files;
        }
        ok("")
    }

    fn checkout(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(tree_path) = context.tree.clone() else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let positional = call.positional();
        let paths = call.paths();
        if !paths.is_empty() {
            let files = match positional.first().copied() {
                Some(spec) => {
                    let Some(commit) = self.resolve(context, spec) else {
                        return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {spec}"));
                    };
                    self.files_of(&commit)
                }
                None => self
                    .trees
                    .get(&tree_path)
                    .map(|tree| tree.index.clone())
                    .unwrap_or_default(),
            };
            if let Some(missing) = paths.iter().find(|path| {
                !files
                    .keys()
                    .any(|name| matches_paths(name, std::slice::from_ref(path)))
            }) {
                return fail(EXIT_FAILED, format!("{MISSING_PATH}: {missing}"));
            }
            for (name, bytes) in files.iter().filter(|(name, _)| matches_paths(name, &paths)) {
                let target = tree_path.join(name);
                if let Some(parent) = target.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(target, bytes);
                if let Some(tree) = self.trees.get_mut(&tree_path) {
                    tree.index.insert(name.clone(), bytes.clone());
                }
            }
            return ok("");
        }
        let created = call.after(FLAG_BRANCH_CREATE).or_else(|| call.after("-B"));
        if let Some(name) = created.map(str::to_string) {
            let start = positional.get(1).copied().unwrap_or(HEAD_REF);
            let Some(commit) = self.resolve(context, start) else {
                return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {start}"));
            };
            if let Some(repo) = self.repos.get_mut(&context.repo) {
                repo.refs
                    .insert(format!("{LOCAL_REF_PREFIX}{name}"), commit.clone());
            }
            let files = self.files_of(&commit);
            self.checkout_files(&tree_path, &files);
            if let Some(tree) = self.trees.get_mut(&tree_path) {
                tree.head = Head::Branch(name);
            }
            return ok("");
        }
        let detach = call.has(DETACH_FLAG);
        let Some(target) = positional.first().copied() else {
            let head = self.resolve(context, HEAD_REF).filter(|_| detach);
            return match (head, self.trees.get_mut(&tree_path)) {
                (Some(commit), Some(tree)) => {
                    tree.head = Head::Detached(commit);
                    ok("")
                }
                _ => fail(EXIT_FATAL, UNSUPPORTED),
            };
        };
        let Some(commit) = self.resolve(context, target) else {
            return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {target}"));
        };
        let is_branch = self.repos.get(&context.repo).is_some_and(|repo| {
            repo.refs
                .contains_key(&format!("{LOCAL_REF_PREFIX}{target}"))
        });
        let files = self.files_of(&commit);
        self.checkout_files(&tree_path, &files);
        if let Some(tree) = self.trees.get_mut(&tree_path) {
            tree.head = if is_branch && !detach {
                Head::Branch(target.to_string())
            } else {
                Head::Detached(commit)
            };
        }
        ok("")
    }

    fn add(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(tree_path) = context.tree.clone() else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let mut filters = call.paths();
        if filters.is_empty() {
            filters = call.positional().into_iter().map(str::to_string).collect();
        }
        let mut disk = scan(&tree_path);
        let Some(tree) = self.trees.get_mut(&tree_path) else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        disk.retain(|name, _| tree.index.contains_key(name) || !ignored(&tree_path, name));
        tree.index
            .retain(|path, _| !matches_paths(path, &filters) || disk.contains_key(path));
        for (path, bytes) in disk
            .iter()
            .filter(|(path, _)| matches_paths(path, &filters))
        {
            tree.index.insert(path.clone(), bytes.clone());
        }
        ok("")
    }

    fn remove_from_index(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(tree) = context
            .tree
            .as_ref()
            .and_then(|path| self.trees.get_mut(path))
        else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let filters = call.paths();
        tree.index.retain(|path, _| !matches_paths(path, &filters));
        ok("")
    }

    fn commit(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(tree_path) = context.tree.clone() else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let message = call.after(MESSAGE_FLAG).unwrap_or_default().to_string();
        let Some(tree) = self.trees.get(&tree_path) else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let parent = self.head_id(tree);
        let index = tree.index.clone();
        let unchanged = parent.as_ref().is_some_and(|id| self.files_of(id) == index);
        if unchanged {
            return Reply {
                code: EXIT_FAILED,
                stdout: "nothing to commit, working tree clean\n".to_string(),
                stderr: String::new(),
            };
        }
        let id = self.make_commit(parent.into_iter().collect(), &message, index);
        self.move_head(&tree_path, &id);
        ok(format!("[{}] {message}\n", &id[..ABBREVIATION_LENGTH]))
    }

    fn merge_command(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(tree_path) = context.tree.clone() else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        if call.has("--abort") {
            return fail(EXIT_FATAL, "fatal: there is no merge to abort");
        }
        let message = call.after(MESSAGE_FLAG).map(str::to_string);
        let target = call
            .positional()
            .into_iter()
            .rev()
            .find(|arg| Some(*arg) != message.as_deref());
        let Some(target) = target else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        let (Some(ours), Some(theirs)) = (
            self.resolve(context, HEAD_REF),
            self.resolve(context, target),
        ) else {
            return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {target}"));
        };
        if self.ancestors(&ours).contains(&theirs) {
            return ok("Already up to date.\n");
        }
        if call.has(FF_ONLY_FLAG) {
            if !self.ancestors(&theirs).contains(&ours) {
                return fail(EXIT_FATAL, "fatal: Not possible to fast-forward, aborting.");
            }
            let files = self.files_of(&theirs);
            self.checkout_files(&tree_path, &files);
            self.move_head(&tree_path, &theirs);
            return ok("");
        }
        let base = self
            .merge_base(&ours, &theirs)
            .map(|id| self.files_of(&id))
            .unwrap_or_default();
        let (merged, conflicts) =
            merge::three_way(&base, &self.files_of(&ours), &self.files_of(&theirs));
        if !conflicts.is_empty() || call.has("--no-commit") {
            return Reply {
                code: EXIT_FAILED,
                stdout: format!(
                    "CONFLICT: automatic merge failed: {}\n",
                    conflicts.join(", ")
                ),
                stderr: String::new(),
            };
        }
        let subject = message.unwrap_or_else(|| format!("Merge {target}"));
        let id = self.make_commit(vec![ours, theirs], &subject, merged.clone());
        self.move_head(&tree_path, &id);
        self.checkout_files(&tree_path, &merged);
        ok(format!("{subject}\n"))
    }

    fn push(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let positional = call.positional();
        let remote = positional
            .first()
            .copied()
            .unwrap_or(ORIGIN_REMOTE)
            .to_string();
        let spec = positional.get(1).copied().unwrap_or(HEAD_REF);
        let forced = spec.starts_with('+') || call.has(FORCE_FLAG) || call.has(FLAG_FORCE_SHORT);
        let spec = spec.trim_start_matches('+');
        let (source, destination) = spec.split_once(':').unwrap_or((spec, spec));
        let destination = if destination == HEAD_REF {
            source
        } else {
            destination
        };
        let destination = destination
            .strip_prefix(LOCAL_REF_PREFIX)
            .unwrap_or(destination);
        let Some(commit) = self.resolve(context, source) else {
            return fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {source}"));
        };
        let Some(url) = self
            .repos
            .get(&context.repo)
            .and_then(|repo| repo.remotes.get(&remote))
            .cloned()
        else {
            return fail(EXIT_FATAL, format!("{NO_SUCH_REMOTE}: {remote}"));
        };
        let reference = format!("{LOCAL_REF_PREFIX}{destination}");
        let existing = self
            .repos
            .get(&url)
            .and_then(|repo| repo.refs.get(&reference))
            .cloned();
        if let Some(old) = existing {
            if !forced && !self.ancestors(&commit).contains(&old) {
                return fail(EXIT_FAILED, "! [rejected] non-fast-forward");
            }
        }
        if let Some(target) = self.repos.get_mut(&url) {
            target.refs.insert(reference, commit.clone());
        }
        if let Some(repo) = self.repos.get_mut(&context.repo) {
            repo.refs
                .insert(format!("{REMOTES_PREFIX}{remote}/{destination}"), commit);
        }
        ok("")
    }

    fn apply(&mut self, call: &Call<'_>, context: &Context) -> Reply {
        let (Some(root), Some(file)) = (&context.tree, call.positional().last().copied()) else {
            return fail(EXIT_FATAL, NOT_A_REPOSITORY);
        };
        let Ok(text) = std::fs::read_to_string(file) else {
            return fail(EXIT_FATAL, format!("error: can't open patch '{file}'"));
        };
        match merge::apply(&text, root, !call.has(CHECK_FLAG)) {
            Ok(()) => ok(""),
            Err(message) => fail(EXIT_FAILED, message),
        }
    }

    fn show(&self, call: &Call<'_>, context: &Context) -> Reply {
        let Some(spec) = call.positional().last().copied() else {
            return fail(EXIT_FATAL, UNSUPPORTED);
        };
        if spec.contains(REVISION_PATH_SEPARATOR) {
            return match self.blob(context, spec) {
                Some(bytes) => Reply {
                    code: EXIT_OK,
                    stdout: String::from_utf8_lossy(&bytes).into_owned(),
                    stderr: String::new(),
                },
                None => fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {spec}")),
            };
        }
        match self.resolve(context, spec) {
            Some(id) => ok(format!(
                "commit {id}\n\n    {}\n",
                self.commits[&id].message
            )),
            None => fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {spec}")),
        }
    }

    pub fn seed(&mut self, workspace: &Path, origin: Option<&Path>, branch: &str, files: &Files) {
        let id = self.make_commit(Vec::new(), "initial", files.clone());
        let heads = format!("{LOCAL_REF_PREFIX}{branch}");
        let mut repo = Repo::default();
        repo.refs.insert(heads.clone(), id.clone());
        let workspace_key = key(workspace);
        write_files(workspace, &Files::new(), files);
        let _ = std::fs::create_dir_all(workspace.join(GIT_DIR));
        if let Some(origin) = origin {
            let origin_key = key(origin);
            let _ = std::fs::create_dir_all(origin);
            let mut bare = Repo::default();
            bare.refs.insert(heads, id.clone());
            self.repos.insert(origin_key.clone(), bare);
            repo.remotes.insert(ORIGIN_REMOTE.to_string(), origin_key);
            repo.refs
                .insert(format!("{REMOTES_PREFIX}{ORIGIN_REMOTE}/{branch}"), id);
            repo.remote_heads
                .insert(ORIGIN_REMOTE.to_string(), branch.to_string());
        }
        self.repos.insert(workspace_key.clone(), repo);
        self.trees.insert(
            workspace_key.clone(),
            Tree {
                repo: workspace_key,
                head: Head::Branch(branch.to_string()),
                index: files.clone(),
            },
        );
    }
}

/// `check-ref-format --branch <name>`: the names git refuses, in short.
fn check_ref_format(call: &Call<'_>) -> Reply {
    let name = call.positional().last().copied().unwrap_or_default();
    let refused = name.is_empty()
        || name.starts_with(['-', '/', '.'])
        || name.ends_with(['/', '.'])
        || name.contains("..")
        || name.contains("//")
        || name.ends_with(".lock")
        || name.contains([' ', '~', '^', ':', '?', '*', '[', '\\']);
    if refused {
        fail(EXIT_FATAL, format!("{UNKNOWN_REVISION} {name}"))
    } else {
        ok(format!("{name}\n"))
    }
}

/// One whole-file hunk of the change of `path`, in the form `apply` reads back.
fn file_patch(path: &str, before: Option<&Vec<u8>>, after: Option<&Vec<u8>>) -> String {
    let name = |side: Option<&Vec<u8>>, prefix: &str| match side {
        Some(_) => format!("{prefix}{path}"),
        None => NO_PATCH_FILE.to_string(),
    };
    let body = |side: Option<&Vec<u8>>, marker: &str| {
        side.map(|bytes| {
            String::from_utf8_lossy(bytes)
                .lines()
                .map(|line| format!("{marker}{line}\n"))
                .collect::<String>()
        })
        .unwrap_or_default()
    };
    let count = |side: Option<&Vec<u8>>| {
        side.map_or(0, |bytes| String::from_utf8_lossy(bytes).lines().count())
    };
    format!(
        "{PATCH_OLD_PREFIX}{}\n{PATCH_NEW_PREFIX}{}\n{PATCH_HUNK_PREFIX}-1,{} +1,{} @@\n{}{}",
        name(before, DIFF_PATH_LEFT),
        name(after, DIFF_PATH_RIGHT),
        count(before),
        count(after),
        body(before, PATCH_REMOVED),
        body(after, PATCH_ADDED),
    )
}

fn line_delta(left: Option<&Vec<u8>>, right: Option<&Vec<u8>>) -> (usize, usize) {
    let text = |bytes: Option<&Vec<u8>>| {
        bytes
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    };
    let (before, after) = (text(left), text(right));
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    let added = new.iter().filter(|line| !old.contains(line)).count();
    let removed = old.iter().filter(|line| !new.contains(line)).count();
    (added, removed)
}
