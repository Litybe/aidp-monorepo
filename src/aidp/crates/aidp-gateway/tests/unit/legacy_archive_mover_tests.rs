use super::*;
use aidp_testkit::TempWorkspace;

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
