use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// What a provider that cannot enforce a restriction does with a launch that carries one.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum UnenforcedRules {
        /// Refuse the launch, naming the rules.
        #[default]
        Refuse = "refuse",
        /// Launch and report the rules that are not enforced.
        Allow = "allow",
    }
}

impl UnenforcedRules {
    /// True for the default, which the config file leaves out.
    pub fn is_refuse(&self) -> bool {
        *self == Self::Refuse
    }
}
