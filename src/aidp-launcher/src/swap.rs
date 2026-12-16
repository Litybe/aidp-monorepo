//! File swaps of an update: current -> `.old`, new copied in, undo on failure. No process logic.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const OLD_SUFFIX: &str = ".old";
pub const NEW_SUFFIX: &str = ".new";

/// How to put one swapped path back as it was.
#[derive(Debug)]
pub struct Undo {
    target: PathBuf,
    old: Option<PathBuf>,
}

pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn remove_any(path: &Path) -> io::Result<()> {
    let result = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Removes `<path>.old`, a file or a folder; errors (still in use) are ignored.
pub fn clean_old(path: &Path) {
    let _ = remove_any(&with_suffix(path, OLD_SUFFIX));
}

/// True when `target` is missing or its bytes differ from `source`.
pub fn file_differs(source: &Path, target: &Path) -> bool {
    !matches!((fs::read(source), fs::read(target)), (Ok(a), Ok(b)) if a == b)
}

fn list_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if let Ok(relative) = path.strip_prefix(root) {
                found.push(relative.to_path_buf());
            }
        }
    }
    found.sort();
    Ok(found)
}

/// True when `target` is missing or its files differ from those of `source`.
pub fn dir_differs(source: &Path, target: &Path) -> bool {
    let (Ok(wanted), Ok(present)) = (list_files(source), list_files(target)) else {
        return true;
    };
    wanted != present
        || wanted
            .iter()
            .any(|relative| file_differs(&source.join(relative), &target.join(relative)))
}

fn copy_dir(source: &Path, target: &Path) -> io::Result<()> {
    for relative in list_files(source)? {
        let to = target.join(&relative);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source.join(&relative), to)?;
    }
    fs::create_dir_all(target)
}

/// Replaces `target` by `source`; the previous file stays as `<target>.old`. `None`: identical, untouched.
pub fn swap_file(source: &Path, target: &Path) -> io::Result<Option<Undo>> {
    if !file_differs(source, target) {
        return Ok(None);
    }
    let old = with_suffix(target, OLD_SUFFIX);
    remove_any(&old)?;
    let had_target = target.exists();
    if had_target {
        fs::rename(target, &old)?;
    }
    if let Err(error) = fs::copy(source, target) {
        let _ = remove_any(target);
        if had_target {
            let _ = fs::rename(&old, target);
        }
        return Err(error);
    }
    Ok(Some(Undo {
        target: target.to_path_buf(),
        old: had_target.then_some(old),
    }))
}

/// Replaces the folder `target` by a copy of `source`, built aside as `.new` then renamed in, so a
/// failure never leaves a half-copied folder; the previous one stays as `<target>.old`.
pub fn swap_dir(source: &Path, target: &Path) -> io::Result<Option<Undo>> {
    if !dir_differs(source, target) {
        return Ok(None);
    }
    let (fresh, old) = (
        with_suffix(target, NEW_SUFFIX),
        with_suffix(target, OLD_SUFFIX),
    );
    remove_any(&fresh)?;
    if let Err(error) = copy_dir(source, &fresh) {
        let _ = remove_any(&fresh);
        return Err(error);
    }
    remove_any(&old)?;
    let had_target = target.exists();
    let installed = (|| {
        if had_target {
            fs::rename(target, &old)?;
        }
        fs::rename(&fresh, target).inspect_err(|_| {
            if had_target {
                let _ = fs::rename(&old, target);
            }
        })
    })();
    if let Err(error) = installed {
        let _ = remove_any(&fresh);
        return Err(error);
    }
    Ok(Some(Undo {
        target: target.to_path_buf(),
        old: had_target.then_some(old),
    }))
}

impl Undo {
    /// Puts the previous file or folder back.
    pub fn apply(&self) -> io::Result<()> {
        remove_any(&self.target)?;
        match &self.old {
            Some(old) => fs::rename(old, &self.target),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aidp-swap-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn swap_file_keeps_the_previous_as_old_and_undo_restores_it() {
        let dir = scratch();
        let (source, target) = (dir.join("new.exe"), dir.join("aidp.exe"));
        put(&source, "v2");
        put(&target, "v1");
        put(&with_suffix(&target, OLD_SUFFIX), "stale");
        let undo = swap_file(&source, &target).unwrap().unwrap();
        assert_eq!(read(&target), "v2");
        assert_eq!(read(&with_suffix(&target, OLD_SUFFIX)), "v1");
        undo.apply().unwrap();
        assert_eq!(read(&target), "v1");
        assert!(!with_suffix(&target, OLD_SUFFIX).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn swap_dir_removes_the_new_folder_when_the_rename_fails() {
        let dir = scratch();
        let (source, target) = (dir.join("src"), dir.join("dist"));
        put(&source.join("a.js"), "v2");
        put(&target.join("a.js"), "v1");
        let held = fs::File::open(target.join("a.js")).unwrap();
        assert!(swap_dir(&source, &target).is_err());
        drop(held);
        assert!(!with_suffix(&target, NEW_SUFFIX).exists());
        assert_eq!(read(&target.join("a.js")), "v1");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_file_skips_an_identical_file() {
        let dir = scratch();
        let (source, target) = (dir.join("new.exe"), dir.join("aidp.exe"));
        put(&source, "same");
        put(&target, "same");
        assert!(swap_file(&source, &target).unwrap().is_none());
        assert!(!with_suffix(&target, OLD_SUFFIX).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_file_with_a_missing_source_leaves_the_target_intact() {
        let dir = scratch();
        let target = dir.join("aidp.exe");
        put(&target, "v1");
        assert!(swap_file(&dir.join("absent.exe"), &target).is_err());
        assert_eq!(read(&target), "v1");
        assert!(!with_suffix(&target, OLD_SUFFIX).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_file_creates_a_missing_target_and_undo_removes_it() {
        let dir = scratch();
        let (source, target) = (dir.join("new.exe"), dir.join("aidp.exe"));
        put(&source, "v2");
        let undo = swap_file(&source, &target).unwrap().unwrap();
        assert_eq!(read(&target), "v2");
        undo.apply().unwrap();
        assert!(!target.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_dir_replaces_the_content_without_leftovers_and_undo_restores_it() {
        let dir = scratch();
        let (source, target) = (dir.join("pkg"), dir.join("dist"));
        put(&source.join("index.html"), "new");
        put(&source.join("assets/app.js"), "js2");
        put(&target.join("index.html"), "old");
        put(&target.join("gone.txt"), "stale");
        let undo = swap_dir(&source, &target).unwrap().unwrap();
        assert_eq!(read(&target.join("index.html")), "new");
        assert_eq!(read(&target.join("assets/app.js")), "js2");
        assert!(!target.join("gone.txt").exists());
        assert!(!with_suffix(&target, NEW_SUFFIX).exists());
        undo.apply().unwrap();
        assert_eq!(read(&target.join("index.html")), "old");
        assert!(target.join("gone.txt").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_dir_skips_an_identical_folder() {
        let dir = scratch();
        let (source, target) = (dir.join("pkg"), dir.join("dist"));
        put(&source.join("index.html"), "same");
        put(&target.join("index.html"), "same");
        assert!(swap_dir(&source, &target).unwrap().is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_dir_with_a_missing_source_leaves_the_target_intact() {
        let dir = scratch();
        let target = dir.join("dist");
        put(&target.join("index.html"), "old");
        assert!(swap_dir(&dir.join("absent"), &target).is_err());
        assert_eq!(read(&target.join("index.html")), "old");
        assert!(!with_suffix(&target, NEW_SUFFIX).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn clean_old_removes_files_and_folders() {
        let dir = scratch();
        let (file, folder) = (dir.join("a.exe"), dir.join("dist"));
        put(&with_suffix(&file, OLD_SUFFIX), "x");
        put(&with_suffix(&folder, OLD_SUFFIX).join("f"), "x");
        clean_old(&file);
        clean_old(&folder);
        assert!(!with_suffix(&file, OLD_SUFFIX).exists());
        assert!(!with_suffix(&folder, OLD_SUFFIX).exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
