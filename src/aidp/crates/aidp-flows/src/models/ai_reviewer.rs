use crate::models::constants::ai_reviewer::{
    DEFAULT_CODE_REVIEW_CHECK, DEFAULT_DIFF_CHECK, DEFAULT_REVIEWER_LOGIN, DEFAULT_REVIEWER_NAME,
};
use crate::models::constants::policy::{TITLE_APPROVED_PREFIX, TITLE_PASSED_NO_APPROVAL_PREFIX};
use crate::models::PolicyAccount;
use serde::Deserialize;

/// Who the AI reviewer is: the logins of its accounts, the name shown in titles and the
/// classifiers it publishes. The default is the historical reviewer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AiReviewer {
    pub logins: Vec<String>,
    pub name: String,
    pub code_review_check: String,
    pub diff_check: String,
}

impl Default for AiReviewer {
    fn default() -> Self {
        Self {
            logins: vec![DEFAULT_REVIEWER_LOGIN.to_string()],
            name: DEFAULT_REVIEWER_NAME.to_string(),
            code_review_check: DEFAULT_CODE_REVIEW_CHECK.to_string(),
            diff_check: DEFAULT_DIFF_CHECK.to_string(),
        }
    }
}

impl AiReviewer {
    /// True when `login` is one of the reviewer's logins, whatever its case.
    pub fn has_login(&self, login: &str) -> bool {
        self.logins
            .iter()
            .any(|known| known.eq_ignore_ascii_case(login))
    }

    pub fn is(&self, account: &PolicyAccount) -> bool {
        self.has_login(&account.login)
    }

    pub fn approved_title(&self) -> String {
        format!("{TITLE_APPROVED_PREFIX}{}", self.name)
    }

    pub fn passed_title(&self) -> String {
        format!("{TITLE_PASSED_NO_APPROVAL_PREFIX}{}", self.name)
    }
}
