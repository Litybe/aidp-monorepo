//! The aidp process entry point.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

fn main() -> std::process::ExitCode {
    aidp_cli::run_binary()
}
