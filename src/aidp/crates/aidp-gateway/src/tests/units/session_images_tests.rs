use super::*;

#[test]
fn refs_cover_windows_posix_markdown_and_media() {
    let text = [
        r"voir D:\art\a.png, puis C:/x/y.webp et ![sprite](D:/o/p q.gif)",
        "MEDIA:/tmp/z.jpeg",
        "/home/u/b.PNG",
    ]
    .join(
        "
",
    );
    assert_eq!(
        extract_image_refs(&text),
        vec![
            "D:/o/p q.gif",
            r"D:\art\a.png",
            "C:/x/y.webp",
            "/tmp/z.jpeg",
            "/home/u/b.PNG"
        ]
    );
}

#[test]
fn refs_ignore_false_positives() {
    let text = r"https://x.io/a.png ./rel/a.png a.png D:\a\notes.txt see D:\a\b.pngx";
    assert!(extract_image_refs(text).is_empty());
}

#[test]
fn split_images_replaces_blocks_by_placeholder() {
    let output = json!([
        {"type": "text", "text": "ok"},
        {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "AAAA"}},
        {"type": "image", "data": "BBBB", "mimeType": "image/gif"}
    ]);
    let (stripped, images) = split_images(&output);
    assert_eq!(images.len(), 2);
    assert_eq!(images[1].media_type, "image/gif");
    assert!(!stripped.to_string().contains("AAAA"));
    assert_eq!(stripped[1]["text"], "[image]");
    assert_eq!(split_images(&json!("plain")).1.len(), 0);
}

#[test]
fn save_inline_dedupes_by_content() {
    let dir = tempfile::tempdir().unwrap();
    let image = InlineImage {
        media_type: "image/png".into(),
        data_base64: "iVBORw0KGgo=".into(),
    };
    let first = save_inline(dir.path(), &image).unwrap();
    assert_eq!(save_inline(dir.path(), &image), Some(first.clone()));
    assert_eq!(first.extension().unwrap(), "png");
    let bad = InlineImage {
        media_type: "text/html".into(),
        ..image
    };
    assert!(save_inline(dir.path(), &bad).is_none());
}

#[test]
fn guard_confines_to_roots_and_image_extensions() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let png = root.path().join("a.png");
    std::fs::write(&png, b"x").unwrap();
    std::fs::write(root.path().join("secret.txt"), b"x").unwrap();
    std::fs::write(outside.path().join("o.png"), b"x").unwrap();
    let roots = vec![root.path().to_path_buf()];
    assert!(guard_image_path(&png.to_string_lossy(), &roots).is_ok());
    let text = root.path().join("secret.txt");
    assert_eq!(
        guard_image_path(&text.to_string_lossy(), &roots),
        Err(Refusal::Forbidden("not an image file"))
    );
    let other = outside.path().join("o.png");
    assert!(matches!(
        guard_image_path(&other.to_string_lossy(), &roots),
        Err(Refusal::Forbidden(_))
    ));
    let traversal = format!(
        "{}/../{}/o.png",
        root.path().display(),
        outside.path().file_name().unwrap().to_string_lossy()
    );
    assert!(matches!(
        guard_image_path(&traversal, &roots),
        Err(Refusal::Forbidden(_))
    ));
    assert!(matches!(
        guard_image_path("a.png", &roots),
        Err(Refusal::BadRequest(_))
    ));
    let missing = root.path().join("nope.png");
    assert_eq!(
        guard_image_path(&missing.to_string_lossy(), &roots),
        Err(Refusal::NotFound)
    );
}

#[test]
fn image_events_keep_only_existing_cited_files() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("r.png");
    std::fs::write(&real, b"x").unwrap();
    let text = format!(
        "{} {}",
        real.display(),
        dir.path().join("ghost.png").display()
    );
    let roots = vec![dir.path().to_path_buf()];
    let mut seen = HashSet::new();
    let events = image_events(
        &dir.path().join("img"),
        Some("t1"),
        &[],
        &text,
        &roots,
        &mut seen,
    );
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["kind"], "image");
    assert_eq!(events[0]["toolUseId"], "t1");
    assert_eq!(events[0]["mediaType"], "image/png");
}

#[test]
fn a_path_split_across_chunks_shows_once() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("r.png");
    std::fs::write(&real, b"x").unwrap();
    let roots = vec![dir.path().to_path_buf()];
    let mut seen = HashSet::new();
    let full = format!("voir {} puis", real.display());
    let (head, tail) = full.split_at(full.find(".png").unwrap() + 2);
    let mut message = String::new();
    let mut raised = 0;
    for chunk in [head, tail, " encore ", &real.display().to_string()] {
        message.push_str(chunk);
        raised += image_events(dir.path(), None, &[], &message, &roots, &mut seen).len();
    }
    assert_eq!(raised, 1);
}

#[test]
fn cited_paths_outside_the_roots_are_not_raised() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("s.png");
    std::fs::write(&secret, b"x").unwrap();
    let roots = vec![root.path().to_path_buf()];
    let events = image_events(
        root.path(),
        None,
        &[],
        &secret.to_string_lossy(),
        &roots,
        &mut HashSet::new(),
    );
    assert!(events.is_empty());
}

#[test]
fn cwd_is_a_root_only_under_an_allowed_root() {
    let allowed = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let allowed_roots = vec![allowed.path().to_path_buf()];
    let inside = allowed.path().join("work");
    let kept = image_roots(
        &allowed_roots,
        PathBuf::from("img"),
        &inside.to_string_lossy(),
    );
    assert!(kept.contains(&inside));
    let dropped = image_roots(
        &allowed_roots,
        PathBuf::from("img"),
        &elsewhere.path().to_string_lossy(),
    );
    assert!(!dropped.contains(&elsewhere.path().to_path_buf()));
}

#[test]
fn an_oversized_base64_payload_is_refused_before_decoding() {
    let dir = tempfile::tempdir().unwrap();
    let huge = InlineImage {
        media_type: "image/png".into(),
        data_base64: "A".repeat((MAX_IMAGE_BYTES / 3 * 4 + 8) as usize),
    };
    assert!(save_inline(dir.path(), &huge).is_none());
}
