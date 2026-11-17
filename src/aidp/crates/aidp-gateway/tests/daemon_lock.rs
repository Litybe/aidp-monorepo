//! A daemon holds `daemon.lock` of its state directory for as long as it runs.

use aidp_gateway::daemon_lock::DaemonLock;
use aidp_gateway::http::{serve_on, HttpConfig};
use aidp_testkit::TempWorkspace;
use std::net::TcpListener;
use std::path::Path;

fn config(state_dir: &Path) -> HttpConfig {
    HttpConfig {
        state_dir: state_dir.to_path_buf(),
        vault_root: std::path::PathBuf::new(),
        hook_token: String::new(),
        ui_token: String::new(),
        read_only: false,
        allowed_origins: Vec::new(),
    }
}

fn listener() -> TcpListener {
    TcpListener::bind(("127.0.0.1", 0)).expect("bind")
}

#[test]
fn a_running_daemon_refuses_a_second_one_and_the_maintenance_commands_until_it_stops() {
    let workspace = TempWorkspace::new("daemon-lock");
    let first = serve_on(listener(), config(workspace.path())).expect("first daemon");

    let second = serve_on(listener(), config(workspace.path()))
        .err()
        .expect("second refused");
    assert!(format!("{second:#}").contains("daemon is running"));
    let maintenance = DaemonLock::exclusive(workspace.path()).unwrap_err();
    assert!(format!("{maintenance:#}").contains("stop it first"));

    first.stop();

    let free = DaemonLock::exclusive(workspace.path()).expect("released once the daemon stopped");
    drop(free);
    let again = serve_on(listener(), config(workspace.path())).expect("restart after the stop");
    again.stop();
}

#[test]
fn two_daemons_on_distinct_state_directories_coexist() {
    let one = TempWorkspace::new("daemon-lock-one");
    let two = TempWorkspace::new("daemon-lock-two");
    let first = serve_on(listener(), config(one.path())).expect("first");
    let second = serve_on(listener(), config(two.path())).expect("second");
    first.stop();
    second.stop();
}

#[test]
fn a_second_daemon_is_refused_before_it_binds_its_port() {
    let workspace = TempWorkspace::new("daemon-lock-before-bind");
    let first = serve_on(listener(), config(workspace.path())).expect("first daemon");
    let taken = listener();
    let port = taken.local_addr().unwrap().port();

    let refusal = aidp_gateway::http::serve(
        std::net::IpAddr::from([127, 0, 0, 1]),
        port,
        Some(workspace.path().to_path_buf()),
        None,
    )
    .err()
    .expect("second daemon refused");

    assert!(
        format!("{refusal:#}").contains("daemon is running"),
        "{refusal:#}"
    );
    drop(taken);
    first.stop();
}
