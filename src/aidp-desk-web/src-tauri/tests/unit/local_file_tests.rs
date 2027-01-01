use super::{open_action, OpenAction};

#[test]
fn only_document_types_are_opened_and_the_rest_is_revealed() {
    let dir = std::env::temp_dir().join(format!("aidp-desk-local-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let action = |name: &str| {
        let file = dir.join(name);
        std::fs::write(&file, "x").unwrap();
        open_action(file.to_str().unwrap())
    };
    for name in [
        "note.TXT", "a.md", "a.json", "a.pdf", "a.log", "a.png", "a.html",
    ] {
        assert_eq!(action(name), Ok(OpenAction::Open), "{name}");
    }
    for name in [
        "run.PS1",
        "x.pyw",
        "x.msc",
        "x.chm",
        "x.pif",
        "x.appref-ms",
        "x.settingcontent-ms",
        "x.command",
        "Makefile",
    ] {
        assert_eq!(action(name), Ok(OpenAction::Reveal), "{name}");
    }
    #[cfg(unix)]
    {
        let link = dir.join("link.command");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(dir.join("note.TXT"), &link).unwrap();
        assert_eq!(open_action(link.to_str().unwrap()), Ok(OpenAction::Reveal));
    }
    assert!(open_action(dir.to_str().unwrap()).is_err());
    assert!(open_action("note.txt").is_err());
    assert!(open_action(dir.join("missing.txt").to_str().unwrap()).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
