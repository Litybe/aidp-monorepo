use super::*;

#[test]
fn start_subscribe_resize_and_close() {
    let mgr = TerminalManager::default();
    let (program, args) = if cfg!(windows) {
        (
            "cmd.exe".to_string(),
            vec!["/C".into(), "echo aidp_pty_ok".into()],
        )
    } else {
        (
            "sh".to_string(),
            vec!["-c".into(), "echo aidp_pty_ok".into()],
        )
    };
    let info = mgr
        .start(StartTerminalRequest {
            program,
            args,
            title: "Test".into(),
            ..Default::default()
        })
        .expect("spawn pty");
    assert!(mgr.list().iter().any(|t| t.id == info.id));
    assert!(mgr.resize(&info.id, 120, 40).is_ok());

    let (mut replay, alive, _, rx) = mgr.subscribe(&info.id).expect("subscribe");
    if alive {
        while let Ok(chunk) = rx.recv_timeout(std::time::Duration::from_secs(3)) {
            match chunk {
                TermChunk::Data(d) => replay.extend_from_slice(&d),
                TermChunk::Exit(_) => break,
            }
        }
    }
    let text = String::from_utf8_lossy(&replay);
    assert!(text.contains("aidp_pty_ok"), "output was: {text:?}");
    assert!(mgr.close(&info.id));
    assert!(!mgr.close(&info.id));
}
