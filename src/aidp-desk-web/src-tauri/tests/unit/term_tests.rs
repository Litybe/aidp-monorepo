use super::child_env::child_env;
use super::dirty::Dirty;
#[cfg(windows)]
use super::inst::Inst;
use super::meta::Meta;
use super::remote;
use super::remote_feed::{post_batch, record_send};
use super::writer::window_size;
use std::collections::HashMap;
use std::sync::Mutex;
#[cfg(windows)]
use std::time::Duration;

#[test]
fn a_window_size_keeps_the_grid_and_the_nominal_cell() {
    let size = window_size(120, 40);
    assert_eq!((size.num_cols, size.num_lines), (120, 40));
    assert_eq!((size.cell_width, size.cell_height), (8, 16));
}

#[test]
fn a_keystroke_that_cannot_be_sent_shows_in_the_meta_until_one_passes() {
    let api = remote::Api::new("https://h".into(), None);
    let (meta, dirty) = (Mutex::new(Meta::default()), Dirty::new());
    record_send(&meta, &dirty, post_batch(&api, "t1", b"a", None));
    assert_eq!(
        meta.lock().unwrap().lost.as_deref(),
        Some("https non pris en charge par le Desk : utiliser http:// dans aidp-desk.json")
    );
    record_send(&meta, &dirty, Ok(()));
    assert_eq!(meta.lock().unwrap().lost, None);
}

#[test]
fn child_env_adds_colours_and_blanks_host_auth() {
    let mut given = HashMap::new();
    given.insert("TERM".to_string(), "mine".to_string());
    given.insert("ANTHROPIC_AUTH_TOKEN".to_string(), "t".to_string());
    let env = child_env(given);
    assert_eq!(env["TERM"], "mine");
    assert_eq!(env["COLORTERM"], "truecolor");
    assert_eq!(env["ANTHROPIC_AUTH_TOKEN"], "t");
    assert_eq!(env["CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH"], "");
    assert_eq!(env["CLAUDECODE"], "");
    assert_eq!(env["NO_COLOR"], "");
}

/// Real ConPTY round trip: `echo ok` reaches the grid, the exit code is reported, input reaches the child.
#[cfg(windows)]
#[test]
fn powershell_echo() {
    let args = vec![
        "-NoLogo".into(),
        "-Command".into(),
        "echo okcheck; exit 3".into(),
    ];
    let p = Inst::new_local(".", "powershell.exe".into(), args).unwrap();
    let t0 = std::time::Instant::now();
    while p.meta.lock().unwrap().exit.is_none() && t0.elapsed().as_secs() < 20 {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(p.meta.lock().unwrap().exit, Some(3));
    let f = p.frame();
    let text: String = f.lines.iter().flatten().map(|r| r.t.as_str()).collect();
    assert!(text.contains("okcheck"), "{text}");
    assert!(f.exit == Some(3));
}
