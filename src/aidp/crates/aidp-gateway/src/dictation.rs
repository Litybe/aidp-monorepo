//! Cloud dictation: turns the Gemini key of `~/.aidp` into a single-use token for a front, with the
//! terms to recognize. The audio goes from the front to Google, never through the daemon.

use crate::models::constants::dictation::{
    DEFAULT_TERMS, HEADER_API_KEY, INVALID_ANSWER, KEY_FILE, MAX_TERMS, NOT_CONFIGURED, TOKEN_URL,
    UNREACHABLE, VOCABULARY_FILE,
};
use crate::models::dictation_session::DictationSession;
use crate::models::enums::ApiStatus;
use crate::models::gemini_auth_token::GeminiAuthToken;
use crate::models::gemini_auth_token_request::GeminiAuthTokenRequest;
use std::collections::HashSet;
use std::path::Path;

type Failure = (ApiStatus, String);

/// The user's terms, then the project names, then the defaults: no blank, no duplicate, capped.
fn vocabulary(user_terms: &str, projects: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    user_terms
        .lines()
        .chain(projects.iter().map(String::as_str))
        .chain(DEFAULT_TERMS.iter().copied())
        .map(|term| term.trim_start_matches('\u{feff}').trim())
        .filter(|term| !term.is_empty() && seen.insert(term.to_lowercase()))
        .take(MAX_TERMS)
        .map(str::to_string)
        .collect()
}

/// Opens a dictation session from the files of `directory`; `NotFound` when no key is stored.
pub fn open_session(
    directory: &Path,
    projects: &[String],
    mint: &dyn Fn(&str) -> Result<String, Failure>,
) -> Result<DictationSession, Failure> {
    let stored = std::fs::read_to_string(directory.join(KEY_FILE)).unwrap_or_default();
    let key = stored.trim_start_matches('\u{feff}').trim();
    if key.is_empty() {
        return Err((ApiStatus::NotFound, NOT_CONFIGURED.to_string()));
    }
    let user_terms = std::fs::read_to_string(directory.join(VOCABULARY_FILE)).unwrap_or_default();
    Ok(DictationSession {
        token: mint(key)?,
        vocabulary: vocabulary(&user_terms, projects),
    })
}

/// Asks Google for a token that opens one live session.
pub fn mint_token(key: &str) -> Result<String, Failure> {
    let answer = crate::net::agent()
        .post(TOKEN_URL)
        .set(HEADER_API_KEY, key)
        .send_json(GeminiAuthTokenRequest { uses: 1 });
    match answer {
        Ok(response) => response
            .into_json::<GeminiAuthToken>()
            .map(|token| token.name)
            .map_err(|_| (ApiStatus::Upstream, INVALID_ANSWER.to_string())),
        Err(ureq::Error::Status(status, _)) => Err((
            ApiStatus::Upstream,
            format!("Gemini refused the key or the request (HTTP {status})"),
        )),
        Err(ureq::Error::Transport(_)) => Err((ApiStatus::Upstream, UNREACHABLE.to_string())),
    }
}

#[cfg(test)]
#[path = "../tests/unit/dictation_tests.rs"]
mod tests;
