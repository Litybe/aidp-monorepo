use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_testkit::write_file::write_file;

#[test]
fn reads_text_under_a_root() {
    let root = TempWorkspace::new("gw-text-ok");
    let file = write_file(root.path(), "src/main.rs", "fn main() {}\n".as_bytes())
        .display()
        .to_string();
    let roots = vec![root.path().to_path_buf()];
    assert_eq!(read_text(&file, &roots), Ok("fn main() {}\n".to_string()));
}

#[test]
fn refuses_a_file_outside_every_root_with_forbidden() {
    let root = TempWorkspace::new("gw-text-root");
    let elsewhere = TempWorkspace::new("gw-text-else");
    let file = write_file(elsewhere.path(), "secret.txt", b"x")
        .display()
        .to_string();
    let roots = vec![root.path().to_path_buf()];
    assert_eq!(
        read_text(&file, &roots),
        Err(Refusal::Forbidden("path is outside the allowed roots"))
    );
}

#[test]
fn refuses_relative_paths_and_parent_segments() {
    let root = TempWorkspace::new("gw-text-rel");
    let roots = vec![root.path().to_path_buf()];
    assert_eq!(
        read_text("notes.txt", &roots),
        Err(Refusal::BadRequest("path must be absolute"))
    );
    let sneaky = format!("{}/../x.txt", root.path().display());
    assert_eq!(
        read_text(&sneaky, &roots),
        Err(Refusal::Forbidden("path must not contain `..`"))
    );
}

#[test]
fn refuses_secrets_git_internals_keys_and_images() {
    let root = TempWorkspace::new("gw-text-deny");
    let roots = vec![root.path().to_path_buf()];
    for name in [
        ".env",
        ".env.local",
        ".git/config",
        "id.pem",
        "pic.png",
        ".ssh/config",
        ".aidp/db.txt",
        ".aidp/worktrees/s1/.env",
        ".aidp/worktrees/s1/.git/config",
        ".aidp/worktrees/s1/.aidp/db.txt",
        ".hermes/cfg.txt",
        ".gnupg/x.txt",
        "id_rsa",
        "id_ed25519",
        "id_ecdsa.pub",
    ] {
        let file = write_file(root.path(), name, b"x").display().to_string();
        assert_eq!(
            read_text(&file, &roots),
            Err(Refusal::Forbidden(NOT_TEXT_REASON)),
            "{name}"
        );
    }
}

#[test]
fn reads_the_files_of_a_session_worktree() {
    let root = TempWorkspace::new("gw-text-worktree");
    let roots = vec![root.path().to_path_buf()];
    let file = write_file(root.path(), ".aidp/worktrees/s1/src/app.css", b"p{}")
        .display()
        .to_string();
    assert_eq!(read_text(&file, &roots), Ok("p{}".to_string()));
}

#[test]
fn refuses_missing_oversized_and_binary_files() {
    let root = TempWorkspace::new("gw-text-limits");
    let roots = vec![root.path().to_path_buf()];
    let missing = root.path().join("gone.txt").to_string_lossy().into_owned();
    assert_eq!(read_text(&missing, &roots), Err(Refusal::NotFound));
    let big = write_file(
        root.path(),
        "big.txt",
        vec![b'a'; MAX_TEXT_BYTES as usize + 1],
    )
    .display()
    .to_string();
    assert_eq!(read_text(&big, &roots), Err(Refusal::TooLarge));
    let binary = write_file(root.path(), "blob.bin", [0xff, 0xfe, 0x00])
        .display()
        .to_string();
    assert_eq!(
        read_text(&binary, &roots),
        Err(Refusal::Unsupported(BINARY_REASON))
    );
}
