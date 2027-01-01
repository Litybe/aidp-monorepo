//! A command with no skill root must name `AIDP_SKILL_ROOT` and must not fall back to the
//! templates of the tree it was built in.

use aidp_cli::embedded::{execute_embedded_with, EmbeddedPorts};
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};

const SKILL_ENV: &str = "AIDP_SKILL_ROOT";
const BACKSLASH: char = '\\';

#[test]
fn moved_binary_without_skill_root_names_the_variable() {
    let sandbox = TempWorkspace::new("skill-root-moved");
    let home = sandbox.path().to_str().unwrap();
    let _env = EnvGuard::with(&[
        (SKILL_ENV, None),
        ("AIDP_VAULT", Some("off")),
        ("HOME", Some(home)),
        ("USERPROFILE", Some(home)),
    ]);

    let result = execute_embedded_with(
        ["pipeline", "show", "dev"].map(str::to_string).to_vec(),
        EmbeddedPorts {
            cwd: Some(sandbox.path().to_path_buf()),
            home: Some(sandbox.path().to_path_buf()),
            ..EmbeddedPorts::default()
        },
    );

    assert_eq!(result.exit_code, 3);
    assert!(
        result.stderr.contains(SKILL_ENV),
        "stderr: {}",
        result.stderr
    );
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let templates_dir = std::path::Path::new(manifest_dir)
        .join("../../../templates")
        .to_string_lossy()
        .replace(BACKSLASH, "/");
    for stream in [
        result.stdout.replace(BACKSLASH, "/"),
        result.stderr.replace(BACKSLASH, "/"),
    ] {
        assert!(!stream.contains(&manifest_dir.replace(BACKSLASH, "/")));
        assert!(!stream.contains(&templates_dir));
    }
}
