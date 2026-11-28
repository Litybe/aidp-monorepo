//! People lists of a policy: who may fill a seat.

use crate::models::constants::policy::{
    FACT_PR_AUTHORS, FACT_PR_OPENED_BY, NEGATION_PREFIX, PATH_SEPARATOR, PEOPLE_BOTS,
    PEOPLE_BOT_PREFIX, PEOPLE_EVERYONE, PEOPLE_HUMANS, PEOPLE_NOBODY,
};
use crate::models::{AiReviewer, PolicyAccount, PullRequestFacts};

/// True when one item of a people list names the account. A team (`org/team`) names nobody:
/// its members are not known here.
pub(crate) fn item_names(
    item: &str,
    account: &PolicyAccount,
    facts: &PullRequestFacts,
    reviewer: &AiReviewer,
) -> bool {
    match item {
        PEOPLE_HUMANS => !account.bot && !reviewer.is(account),
        PEOPLE_BOTS => account.bot,
        PEOPLE_EVERYONE => true,
        PEOPLE_NOBODY => false,
        FACT_PR_AUTHORS => facts.authors.iter().any(|author| author.is(account)),
        FACT_PR_OPENED_BY => facts.opened_by.is(account),
        _ => match item.strip_prefix(PEOPLE_BOT_PREFIX) {
            Some(name) if reviewer.has_login(name) => account.bot && reviewer.is(account),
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
pub fn admits(
    from: &[String],
    account: &PolicyAccount,
    facts: &PullRequestFacts,
    reviewer: &AiReviewer,
) -> bool {
    let mut admitted = false;
    for item in from {
        match item.strip_prefix(NEGATION_PREFIX) {
            Some(excluded) if item_names(excluded, account, facts, reviewer) => return false,
            Some(_) => {}
            None => admitted |= item_names(item, account, facts, reviewer),
        }
    }
    admitted
}

#[cfg(test)]
#[path = "../../tests/unit/policy_people_tests.rs"]
mod tests;
