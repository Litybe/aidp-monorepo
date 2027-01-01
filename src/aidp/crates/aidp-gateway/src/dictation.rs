//! Cloud dictation: turns the Gemini key of `~/.aidp` into a single-use token for a front, with the
//! terms to recognize. The audio goes from the front to Google, never through the daemon.

use crate::models::constants::dictation::{
    DEFAULT_TERMS, KEY_FILE, MAX_TERMS, NOT_CONFIGURED, TOKEN_URL, VOCABULARY_FILE,
};
use crate::models::dictation_session::DictationSession;
use crate::models::gemini_auth_token::GeminiAuthToken;
use crate::models::gemini_auth_token_request::GeminiAuthTokenRequest;
use aidp_gateway_base::models::enums::api_status::ApiStatus;
use aidp_util::text::read_text_file;
use aidp_util::text::strip_bom;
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
        .map(|term| strip_bom(term).trim())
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
    let stored = read_text_file(directory.join(KEY_FILE)).unwrap_or_default();
    let key = stored.trim();
    if key.is_empty() {
        return Err((ApiStatus::NotFound, NOT_CONFIGURED.to_string()));
    }
    let user_terms = read_text_file(directory.join(VOCABULARY_FILE)).unwrap_or_default();
    Ok(DictationSession {
        token: mint(key)?,
        vocabulary: vocabulary(&user_terms, projects),
    })
}

/// Asks Google for a token that opens one live session.
pub fn mint_token(key: &str) -> Result<String, Failure> {
    let answer = crate::net::agent()
        .post(TOKEN_URL)
        .set("x-goog-api-key", key)
        .send_json(GeminiAuthTokenRequest { uses: 1 });
    match answer {
        Ok(response) => response
            .into_json::<GeminiAuthToken>()
            .map(|token| token.name)
            .map_err(|_| {
                (
                    ApiStatus::Upstream,
                    "Gemini answered without a token".to_string(),
                )
            }),
        Err(ureq::Error::Status(status, _)) => Err((
            ApiStatus::Upstream,
            format!("Gemini refused the key or the request (HTTP {status})"),
        )),
        Err(ureq::Error::Transport(_)) => {
            Err((ApiStatus::Upstream, "Gemini is unreachable".to_string()))
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/dictation_tests.rs"]
mod tests;
