use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

#[test]
fn a_file_moves_and_never_overwrites() {
    let root = TempWorkspace::new("archive-move-file");
    let source = root.child("a/file.txt");
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    fs::write(&source, "one").unwrap();
    let destination = root.child("out/deep/file.txt");
    move_path(&source, &destination).unwrap();
    assert!(!source.exists());
    assert_eq!(fs::read_to_string(&destination).unwrap(), "one");
    fs::write(&source, "two").unwrap();
    assert!(move_path(&source, &destination).is_err());
    assert_eq!(fs::read_to_string(&source).unwrap(), "two");
    assert_eq!(fs::read_to_string(&destination).unwrap(), "one");
}

fn populated_tree(root: &TempWorkspace, files: usize) -> PathBuf {
    let source = root.child("TODO");
    for index in 0..files {
        let path = source.join(format!("dir{}/f{index}.md", index % 3));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("content {index}")).unwrap();
    }
    source
}

fn count_files(path: &Path) -> usize {
    if path.is_file() {
        return 1;
    }
    fs::read_dir(path)
        .map(|entries| entries.flatten().map(|e| count_files(&e.path())).sum())
        .unwrap_or(0)
}

#[test]
fn the_file_by_file_move_moves_a_whole_folder_and_removes_the_source() {
    let root = TempWorkspace::new("archive-copy-folder");
    let source = populated_tree(&root, 7);
    fs::create_dir_all(source.join("empty")).unwrap();
    let destination = root.child("archive/TODO");
    fs::create_dir_all(&destination).unwrap();
    let outcome = move_tree(&source, &destination, &REAL_OPS);
    assert_eq!(outcome.error, None);
    assert_eq!(outcome.moved.len(), 7);
    assert!(!source.exists());
    assert_eq!(count_files(&destination), 7);
}

#[test]
fn a_source_file_that_cannot_be_removed_loses_nothing_and_a_rerun_resumes() {
    let root = TempWorkspace::new("archive-undeletable");
    let source = populated_tree(&root, 12);
    let destination = root.child("archive/TODO");
    fs::create_dir_all(&destination).unwrap();
    let stuck = source.join("dir1/f4.md");
    let refuse = |path: &Path| {
        if path == stuck {
            Err(std::io::Error::other("locked"))
        } else {
            fs::remove_file(path)
        }
    };
    let ops = FileOps {
        rename: &|from, to| {
            if from == stuck {
                Err(std::io::Error::other("cross-volume"))
            } else {
                fs::rename(from, to)
            }
        },
        remove_file: &refuse,
    };
    let outcome = move_tree(&source, &destination, &ops);
    assert!(outcome.error.as_deref().unwrap().contains("f4.md"));
    assert_eq!(outcome.moved.len() + outcome.remaining.len(), 12);
    for index in 0..12 {
        let relative = format!("dir{}/f{index}.md", index % 3);
        let places = [source.join(&relative), destination.join(&relative)]
            .iter()
            .filter(|path| path.is_file())
            .count();
        assert!(places >= 1, "{relative} exists nowhere");
    }
    assert!(destination.join("dir1/f4.md").is_file());
    for file in &outcome.moved {
        assert!(!file.exists());
    }
    for file in &outcome.remaining {
        assert!(file.exists());
    }
    let rerun = move_tree(&source, &destination, &REAL_OPS);
    assert_eq!(rerun.error, None);
    assert!(!source.exists());
    assert_eq!(count_files(&destination), 12);
}

#[test]
fn content_comparison_catches_a_difference_of_equal_length() {
    let root = TempWorkspace::new("archive-compare");
    fs::write(root.child("left"), "abc").unwrap();
    fs::write(root.child("right"), "abd").unwrap();
    assert!(!same_content(&root.child("left"), &root.child("right")).unwrap());
    fs::write(root.child("right"), "abc").unwrap();
    assert!(same_content(&root.child("left"), &root.child("right")).unwrap());
}

#[test]
fn a_read_only_source_file_is_made_removable_before_its_verified_copy_is_dropped() {
    let root = TempWorkspace::new("archive-read-only");
    let source = populated_tree(&root, 3);
    let locked = source.join("dir0/f0.md");
    let mut permissions = fs::metadata(&locked).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&locked, permissions).unwrap();
    let destination = root.child("archive/TODO");
    fs::create_dir_all(&destination).unwrap();
    let refuse_read_only = |path: &Path| {
        if fs::metadata(path)?.permissions().readonly() {
            return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        }
        fs::remove_file(path)
    };
    let never_rename =
        |_: &Path, _: &Path| -> std::io::Result<()> { Err(std::io::ErrorKind::Other.into()) };
    let ops = FileOps {
        rename: &never_rename,
        remove_file: &refuse_read_only,
    };
    let outcome = move_tree(&source, &destination, &ops);
    assert_eq!(outcome.error, None);
    assert_eq!(outcome.moved.len(), 3);
    assert!(!source.exists());
    assert_eq!(
        fs::read_to_string(destination.join("dir0/f0.md")).unwrap(),
        "content 0"
    );
}

#[cfg(unix)]
#[test]
fn removing_the_empty_folders_never_follows_a_link_to_a_folder() {
    let root = TempWorkspace::new("archive-link");
    let outside = root.child("outside");
    fs::create_dir_all(outside.join("empty-inside")).unwrap();
    let source = root.child("TODO");
    fs::create_dir_all(source.join("empty")).unwrap();
    std::os::unix::fs::symlink(&outside, source.join("link")).unwrap();
    assert!(remove_empty_dirs(&source).is_err());
    assert!(outside.join("empty-inside").is_dir());
    assert!(source.join("link").exists());
}

#[cfg(unix)]
mod links {
    use super::*;

    fn refuse_rename(_: &Path, _: &Path) -> std::io::Result<()> {
        Err(std::io::Error::other("cross-device link"))
    }

    #[test]
    fn a_link_to_a_folder_is_recreated_at_the_destination_and_its_target_is_untouched() {
        let root = TempWorkspace::new("archive-move-link");
        let source = root.child("TODO");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("note.md"), "note").unwrap();
        let target = root.child("elsewhere/attachments");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("a.png"), "png").unwrap();
        std::os::unix::fs::symlink(&target, source.join("attachments")).unwrap();
        let destination = root.child("archive/TODO");
        let ops = FileOps {
            rename: &refuse_rename,
            remove_file: &|path| fs::remove_file(path),
        };

        let outcome = move_tree(&source, &destination, &ops);

        assert_eq!(outcome.error, None);
        assert!(!source.exists());
        assert_eq!(
            fs::read_to_string(destination.join("note.md")).unwrap(),
            "note"
        );
        let link = destination.join("attachments");
        assert!(fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(fs::read_link(&link).unwrap(), target);
        assert_eq!(fs::read_to_string(target.join("a.png")).unwrap(), "png");
    }

    #[test]
    fn an_entry_that_is_itself_a_link_to_a_folder_moves_as_a_link() {
        let root = TempWorkspace::new("archive-move-root-link");
        let target = root.child("elsewhere/TODO");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("a.md"), "a").unwrap();
        let source = root.child("TODO");
        std::os::unix::fs::symlink(&target, &source).unwrap();
        let destination = root.child("archive/TODO");
        let ops = FileOps {
            rename: &refuse_rename,
            remove_file: &|path| fs::remove_file(path),
        };

        let outcome = move_tree(&source, &destination, &ops);

        assert_eq!(outcome.error, None);
        assert!(fs::symlink_metadata(&source).is_err());
        assert_eq!(fs::read_link(&destination).unwrap(), target);
        assert_eq!(fs::read_to_string(target.join("a.md")).unwrap(), "a");
    }
}
