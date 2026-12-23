use crate::models::budget_section::BudgetSection;
use crate::models::dispatcher_section::DispatcherSection;
use aidp_tickets::config::Config;
use serde::Serialize;

/// Body of `GET /api/settings/budget`: the YAML keys of `config.yaml`, unchanged.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BudgetSettings {
    pub budget: BudgetSection,
    pub dispatcher: DispatcherSection,
}

impl From<&Config> for BudgetSettings {
    fn from(config: &Config) -> Self {
        BudgetSettings {
            budget: BudgetSection::from(&config.budget),
            dispatcher: DispatcherSection::from(&config.dispatcher),
        }
    }
}
