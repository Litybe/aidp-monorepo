use crate::models::constants::policy::BOT_LOGIN_SUFFIX;
use serde::{Deserialize, Serialize};

/// A GitHub account a policy reads: its login without the `[bot]` suffix, and whether it is a bot.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct PolicyAccount {
    pub login: String,
    #[serde(default)]
    pub bot: bool,
}

impl PolicyAccount {
    /// Builds the account from a raw login; a `[bot]` suffix marks a bot and is dropped.
    pub fn new(login: &str, bot: bool) -> Self {
        let trimmed = login.trim();
        match trimmed.strip_suffix(BOT_LOGIN_SUFFIX) {
            Some(name) => Self {
                login: name.to_string(),
                bot: true,
            },
            None => Self {
                login: trimmed.to_string(),
                bot,
            },
        }
    }

    pub fn is(&self, other: &Self) -> bool {
        self.bot == other.bot && self.login.eq_ignore_ascii_case(&other.login)
    }
}
