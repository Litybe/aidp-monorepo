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
    let events = image_events(&dir.path().join("img"), Some("t1"), &[], &text);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["kind"], "image");
    assert_eq!(events[0]["toolUseId"], "t1");
    assert_eq!(events[0]["mediaType"], "image/png");
}
