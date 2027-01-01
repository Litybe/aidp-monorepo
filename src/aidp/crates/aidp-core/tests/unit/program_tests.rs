use super::*;

fn test_exts() -> Vec<String> {
    if cfg!(windows) {
        vec![".EXE".to_string()]
    } else {
        Vec::new()
    }
}

#[test]
fn resolve_program_in_skips_empty_path_entries() {
    let cwd_standin = tempfile::tempdir().unwrap();
    let bin = if cfg!(windows) { "gh.exe" } else { "gh" };
    std::fs::write(cwd_standin.path().join(bin), b"").unwrap();
    let real = cwd_standin.path().join("empty-dir");
    std::fs::create_dir(&real).unwrap();
    let real = real.to_string_lossy().into_owned();
    #[cfg(windows)]
    let sep = ";";
    #[cfg(not(windows))]
    let sep = ":";
    let cases = [
        format!("{sep}{real}"),
        format!("{real}{sep}{sep}{real}"),
        format!("{real}{sep}"),
        format!("{sep}{sep}"),
    ];
    let exts = test_exts();
    for case in &cases {
        let got = resolve_program_in(std::ffi::OsStr::new(case), &exts, "gh");
        if let Some(p) = got {
            assert!(p.is_absolute(), "relative path {p:?} for PATH {case:?}");
            assert_ne!(p, std::path::PathBuf::from(bin));
        }
        // `cargo test` runs from the crate dir, which holds `Cargo.toml`: an
        // unfiltered empty entry would resolve it as the relative `Cargo.toml`.
        let cwd_hit =
            resolve_program_in(std::ffi::OsStr::new(case), &[".toml".to_string()], "Cargo");
        assert_eq!(cwd_hit, None, "cwd file resolved for PATH {case:?}");
    }
}

#[test]
fn resolve_program_in_finds_file_in_listed_dir() {
    let dir = tempfile::tempdir().unwrap();
    let bin = if cfg!(windows) { "tool.exe" } else { "tool" };
    std::fs::write(dir.path().join(bin), b"").unwrap();
    let got = resolve_program_in(dir.path().as_os_str(), &test_exts(), "tool")
        .expect("tool should resolve");
    assert!(got.is_absolute());
    let file = got.file_name().unwrap().to_string_lossy().to_lowercase();
    assert_eq!(file, bin);
}

#[test]
fn resolve_program_finds_cargo() {
    let p = resolve_program("cargo").expect("cargo should be resolvable on PATH");
    assert!(p.is_absolute());
    assert!(p.is_file());
}

#[test]
fn resolve_program_returns_none_for_missing_binary() {
    assert!(resolve_program("zzz-inexistant-binary-aidp").is_none());
}
