use serde::{Deserialize, Serialize};

/// What a provider that cannot enforce a restriction does with a launch that carries one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum UnenforcedRules {
    /// Refuse the launch, naming the rules.
    #[default]
    Refuse,
    /// Launch and report the rules that are not enforced.
    Allow,
}

impl UnenforcedRules {
    /// Every value, in display order.
    pub const ALL: [Self; 2] = [Self::Refuse, Self::Allow];

    /// The word the config file uses.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Refuse => "refuse",
            Self::Allow => "allow",
        }
    }

    /// True for the default, which the config file leaves out.
    pub fn is_refuse(&self) -> bool {
        *self == Self::Refuse
    }
}
