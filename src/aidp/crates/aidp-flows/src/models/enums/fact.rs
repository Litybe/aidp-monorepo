use super::{ListFact, NumberFact};
use crate::models::constants::policy::{
    FACT_PR_APPROVED_BY, FACT_PR_AUTHORS, FACT_PR_BASE, FACT_PR_OPENED_BY,
};

/// The left side of a comparison: a fact of the pull request, else a classifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fact {
    Number(NumberFact),
    List(ListFact),
    Base,
    OpenedBy,
    Classifier(String),
}

impl From<String> for Fact {
    fn from(name: String) -> Self {
        if let Some(number) = NumberFact::from_label(&name) {
            return Self::Number(number);
        }
        match name.as_str() {
            FACT_PR_AUTHORS => Self::List(ListFact::Authors),
            FACT_PR_APPROVED_BY => Self::List(ListFact::ApprovedBy),
            FACT_PR_BASE => Self::Base,
            FACT_PR_OPENED_BY => Self::OpenedBy,
            _ => Self::Classifier(name),
        }
    }
}
