//! Replays recorded Claude stream-json lines as the typed events a provider emits.

use aidp_gateway::claude_events::claude_line_events;
use aidp_testkit::fake_provider_script::FakeScript;

/// `script` followed by the events the Claude provider derives from `line`.
pub fn emit_claude_line(script: FakeScript, line: &str) -> FakeScript {
    claude_line_events(line, None)
        .into_iter()
        .fold(script, FakeScript::emit)
}

/// A script that replays every line of `stream`.
pub fn claude_script(stream: &str) -> FakeScript {
    stream.lines().fold(FakeScript::new(), |script, line| {
        emit_claude_line(script, line)
    })
}
