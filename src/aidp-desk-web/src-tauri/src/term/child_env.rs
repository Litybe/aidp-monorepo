use aidp_api_types::models::constants::host_auth::HOST_AUTH_ENV;
use std::collections::HashMap;

/// Colour capabilities announced to the child (ConPTY sets none): a provider value still wins.
const COLOR_ENV: [(&str, &str); 3] = [
    ("TERM", "xterm-256color"),
    ("COLORTERM", "truecolor"),
    ("FORCE_COLOR", "3"),
];
/// Blanked with the host login variables: the nested-session marker and the colour opt-out.
const BLANKED_EXTRA: [&str; 2] = ["CLAUDECODE", "NO_COLOR"];

/// Environment of a terminal child: the given one, colour defaults, host auth blanked.
pub fn child_env(mut env: HashMap<String, String>) -> HashMap<String, String> {
    for (name, value) in COLOR_ENV {
        env.entry(name.into()).or_insert_with(|| value.into());
    }
    for name in HOST_AUTH_ENV.into_iter().chain(BLANKED_EXTRA) {
        env.entry(name.into()).or_default();
    }
    env
}
