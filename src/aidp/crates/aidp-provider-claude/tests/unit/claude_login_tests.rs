use super::*;

/// A program path that is absolute on this platform.
const ABSOLUTE_PROGRAM: &str = if cfg!(windows) {
    "C:/opt/bin/claude"
} else {
    "/opt/bin/claude"
};

/// The probe runs the program every Claude command runs: `AIDP_CLAUDE_BIN`, else the configured one.
#[test]
fn the_probe_runs_the_resolved_program() {
    let bin = std::env::current_exe().unwrap();
    let _env = aidp_testkit::env_guard::EnvGuard::set("AIDP_CLAUDE_BIN", bin.to_str().unwrap());
    assert_eq!(
        login_probe_command("./bin/claude").program,
        bin.to_string_lossy()
    );
    drop(_env);
    let _env = aidp_testkit::env_guard::EnvGuard::with(&[("AIDP_CLAUDE_BIN", None)]);
    let probe = login_probe_command(ABSOLUTE_PROGRAM);
    assert_eq!(probe.program, ABSOLUTE_PROGRAM);
    assert_eq!(probe.args, AUTH_ARGS.map(str::to_string).to_vec());
}
