use super::*;

struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("aidp-util-fs-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_write_replaces_the_content_and_leaves_no_temporary_file() {
    let folder = Folder::new("replace");
    let path = folder.0.join("state.json");

    write_atomic(&path, b"first").unwrap();
    write_atomic(&path, b"second").unwrap();

    assert_eq!(fs::read(&path).unwrap(), b"second");
    assert_eq!(folder.names(), ["state.json"]);
}

#[test]
fn a_missing_parent_folder_is_an_error_and_is_not_created() {
    let folder = Folder::new("parent");
    let path = folder.0.join("absent").join("state.json");

    let error = write_atomic(&path, b"data").unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert!(folder.names().is_empty());
}

#[test]
fn a_failed_rename_removes_the_temporary_file() {
    let folder = Folder::new("rename");
    let path = folder.0.join("taken");
    fs::create_dir_all(path.join("child")).unwrap();

    assert!(write_atomic(&path, b"data").is_err());

    assert_eq!(folder.names(), ["taken"]);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_stays_a_link_and_its_target_keeps_its_mode() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("link");
    let target = folder.0.join("real.json");
    let link = folder.0.join("link.json");
    fs::write(&target, b"old").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink("real.json", &link).unwrap();

    write_atomic(&link, b"new").unwrap();

    assert!(fs::symlink_metadata(&link)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(fs::read(&target).unwrap(), b"new");
    let mode = fs::metadata(&target).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[cfg(unix)]
#[test]
fn a_device_is_written_in_place() {
    write_atomic(Path::new("/dev/null"), b"x").unwrap();
}

#[cfg(unix)]
#[test]
fn a_new_private_file_is_readable_by_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("private");
    let path = folder.0.join("secrets.json");

    write_atomic_private(&path, b"data").unwrap();

    assert_eq!(fs::read(&path).unwrap(), b"data");
    let mode = fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_file_over_the_cap_is_refused_and_one_at_the_cap_is_read() {
    let folder = Folder::new("capped");
    let file = folder.0.join("a");
    fs::write(&file, "abcd").unwrap();
    assert_eq!(read_capped(&file, 4).unwrap(), b"abcd");
    assert!(matches!(
        read_capped(&file, 3),
        Err(ReadCappedError::TooLarge)
    ));
    assert_eq!(read_prefix(&file, 3).unwrap(), b"abc");
    assert!(matches!(
        read_capped(&folder.0.join("none"), 4),
        Err(ReadCappedError::Io(error)) if error.kind() == io::ErrorKind::NotFound
    ));
    fs::write(&file, [0xff]).unwrap();
    assert!(matches!(
        read_text_capped(&file, 4),
        Err(ReadCappedError::Io(error)) if error.kind() == io::ErrorKind::InvalidData
    ));
}
