/// Answer of a condition: a classifier with no result leaves it unanswered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionAnswer {
    True,
    False,
    NoResult,
}

impl ConditionAnswer {
    pub fn from_bool(value: bool) -> Self {
        if value {
            Self::True
        } else {
            Self::False
        }
    }

    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::False, _) | (_, Self::False) => Self::False,
            (Self::NoResult, _) | (_, Self::NoResult) => Self::NoResult,
            _ => Self::True,
        }
    }

    pub fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::True, _) | (_, Self::True) => Self::True,
            (Self::NoResult, _) | (_, Self::NoResult) => Self::NoResult,
            _ => Self::False,
        }
    }
}
