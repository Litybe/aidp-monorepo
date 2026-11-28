//! People lists of a policy: who may fill a seat.

use crate::models::constants::policy::{
    CLAUDE_LOGIN, FACT_PR_AUTHORS, FACT_PR_OPENED_BY, NEGATION_PREFIX, PATH_SEPARATOR, PEOPLE_BOTS,
    PEOPLE_BOT_PREFIX, PEOPLE_EVERYONE, PEOPLE_HUMANS, PEOPLE_NOBODY,
};
use crate::models::{PolicyAccount, PullRequestFacts};

fn is_claude(account: &PolicyAccount) -> bool {
    account.login.eq_ignore_ascii_case(CLAUDE_LOGIN)
}

/// True when one item of a people list names the account. A team (`org/team`) names nobody:
/// its members are not known here.
pub(crate) fn item_names(item: &str, account: &PolicyAccount, facts: &PullRequestFacts) -> bool {
    match item {
        PEOPLE_HUMANS => !account.bot && !is_claude(account),
        PEOPLE_BOTS => account.bot,
        PEOPLE_EVERYONE => true,
        PEOPLE_NOBODY => false,
        FACT_PR_AUTHORS => facts.authors.iter().any(|author| author.is(account)),
        FACT_PR_OPENED_BY => facts.opened_by.is(account),
        _ => match item.strip_prefix(PEOPLE_BOT_PREFIX) {
            Some(CLAUDE_LOGIN) => account.bot && is_claude(account),
            Some(name) => account.bot && account.login.eq_ignore_ascii_case(name),
            None => {
                !item.contains(PATH_SEPARATOR)
                    && !account.bot
                    && account.login.eq_ignore_ascii_case(item)
            }
        },
    }
}

/// True when the people list admits the account: one item names it and no `!` item does.
pub fn admits(from: &[String], account: &PolicyAccount, facts: &PullRequestFacts) -> bool {
    let mut admitted = false;
    for item in from {
        match item.strip_prefix(NEGATION_PREFIX) {
            Some(excluded) if item_names(excluded, account, facts) => return false,
            Some(_) => {}
            None => admitted |= item_names(item, account, facts),
        }
    }
    admitted
}

#[cfg(test)]
#[path = "../../tests/unit/policy_people_tests.rs"]
mod tests;
