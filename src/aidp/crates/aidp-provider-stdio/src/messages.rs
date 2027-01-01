//! The messages the one-shot providers word the same way, around their CLI's name.

/// Declares those messages: `$name` as shown, `$bin` as run, `$noun` for what resumes a session;
/// the caller words `STARTUP_SILENCE_MESSAGE`.
#[macro_export]
macro_rules! cli_messages {
    ($name:literal, $bin:literal, $noun:literal) => {
        pub const UNSUPPORTED_MCP_MESSAGE: &str = concat!(
            "the ",
            $name,
            " provider takes no MCP configuration from aidp (strict mode, servers or a named configuration): remove it or use another provider"
        );
        pub const UNENFORCED_REFUSAL_HEAD: &str = concat!(
            "the ",
            $name,
            " provider cannot enforce these restrictions: "
        );
        pub const UNENFORCED_REFUSAL_TAIL: &str =
            "; set `unenforced_rules` to `allow` on the provider entry to launch without them";
        pub const IMAGES_UNSUPPORTED_MESSAGE: &str =
            concat!("the ", $name, " provider takes text messages only");
        pub const TURN_RUNNING_MESSAGE: &str = concat!(
            "the ",
            $name,
            " CLI is still answering the previous message: wait for its turn to end"
        );
        pub const NO_SESSION_MESSAGE: &str = concat!(
            "the ",
            $name,
            " CLI reported no ",
            $noun,
            ", so this session cannot be continued: start a new one"
        );
        pub const EXIT_MESSAGE_PREFIX: &str = concat!($name, " CLI exited with code");
        pub const NO_EXIT_CODE_MESSAGE: &str = concat!($name, " CLI ended without an exit code");
        pub const ARGUMENTS_MESSAGE_PREFIX: &str =
            concat!($name, " CLI refused its arguments (exit code 2)");
        pub const LIST_MODELS_FAILED: &str =
            concat!("the ", $name, " CLI did not return its model list");
        pub const SESSION_MESSAGES: $crate::SessionMessages = $crate::SessionMessages {
            images_unsupported: IMAGES_UNSUPPORTED_MESSAGE,
            inactivity: INACTIVITY_MESSAGE,
            no_session: NO_SESSION_MESSAGE,
            prompt_write_log: PROMPT_WRITE_LOG_MESSAGE,
            session_id_dropped: SESSION_ID_DROPPED_LOG,
            startup_silence: STARTUP_SILENCE_MESSAGE,
            stderr_log: STDERR_LOG_MESSAGE,
            turn_running: TURN_RUNNING_MESSAGE,
        };
        pub const EMPTY_ERROR_MESSAGE: &str = concat!($name, " CLI reported an error");
        pub const STDERR_LOG_MESSAGE: &str = concat!($bin, " stderr");
        pub const PROMPT_WRITE_LOG_MESSAGE: &str = concat!("cannot write the prompt to ", $bin);
        pub const UNENFORCED_LOG_MESSAGE: &str =
            concat!($bin, " launch runs with unenforced restrictions");
        pub const BUDGET_RULE: &str = concat!(
            "the spend cap `max_budget_usd` (the ",
            $name,
            " CLI reports no cost, so it is never checked)"
        );
        pub const MCP_DROPPED_NOTICE: &str = concat!(
            "the ",
            $name,
            " provider takes no MCP configuration from aidp: the session runs without the `rag` search server"
        );
        pub const INACTIVITY_MESSAGE: &str = concat!(
            $name,
            " CLI stopped answering: no output for too long, the process was killed"
        );
        pub const SESSION_ID_DROPPED_LOG: &str = concat!(
            $bin,
            " reported a ",
            $noun,
            " that is not a valid identifier: it is ignored and the session cannot be continued"
        );
    };
}
