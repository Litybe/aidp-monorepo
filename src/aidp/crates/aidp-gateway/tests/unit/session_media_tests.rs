use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_testkit::write_file::write_file;

#[test]
fn media_mime_covers_audio_and_video() {
    assert_eq!(media_mime("MP3"), Some("audio/mpeg"));
    assert_eq!(media_mime("m4a"), Some("audio/mp4"));
    assert_eq!(media_mime("mkv"), Some("video/x-matroska"));
    assert_eq!(media_mime("txt"), None);
}

#[test]
fn range_forms_and_bounds() {
    assert_eq!(
        parse_range("bytes=0-9", 100),
        Some(RangeSpan::Satisfiable(0, 9))
    );
    assert_eq!(
        parse_range("bytes=90-", 100),
        Some(RangeSpan::Satisfiable(90, 99))
    );
    assert_eq!(
        parse_range("bytes=-10", 100),
        Some(RangeSpan::Satisfiable(90, 99))
    );
    assert_eq!(
        parse_range("bytes=50-500", 100),
        Some(RangeSpan::Satisfiable(50, 99))
    );
    assert_eq!(
        parse_range("bytes=100-120", 100),
        Some(RangeSpan::Unsatisfiable)
    );
    assert_eq!(parse_range("", 100), None);
    assert_eq!(parse_range("bytes=a-b", 100), None);
}

#[test]
fn serves_audio_inline_and_refuses_other_files() {
    let root = TempWorkspace::new("gw-media");
    let roots = vec![root.path().to_path_buf()];
    let song = write_file(root.path(), "a.mp3", b"abc")
        .display()
        .to_string();
    let file = read_session_file(&song, &roots, false).unwrap();
    assert_eq!(file.content_type, "audio/mpeg");
    assert_eq!(file.content_disposition, None);
    let notes = write_file(root.path(), "n.txt", b"x").display().to_string();
    assert!(read_session_file(&notes, &roots, false).is_err());
}

#[test]
fn download_serves_any_file_but_never_secrets() {
    let root = TempWorkspace::new("gw-download");
    let roots = vec![root.path().to_path_buf()];
    let notes = write_file(root.path(), "n.txt", b"x").display().to_string();
    let file = read_session_file(&notes, &roots, true).unwrap();
    assert_eq!(file.content_type, "application/octet-stream");
    assert_eq!(
        file.content_disposition.as_deref(),
        Some("attachment; filename=\"n.txt\"")
    );
    let secret = write_file(root.path(), ".env", b"K=1")
        .display()
        .to_string();
    assert!(matches!(
        read_session_file(&secret, &roots, true),
        Err(Refusal::Forbidden(_))
    ));
}
