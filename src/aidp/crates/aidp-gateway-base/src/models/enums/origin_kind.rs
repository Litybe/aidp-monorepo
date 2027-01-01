use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Launch origins the gateway distinguishes by behaviour.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum OriginKind {
        Api = "api",
        Ui = "ui",
        Ci = "ci",
        Flow = "flow",
        Review = "review",
        Run = "run",
        PrFix = "pr-fix",
        Dispatcher = "dispatcher",
        Preset = "preset",
        StudioChat = "studio-chat",
    }
}

impl std::str::FromStr for OriginKind {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::from_label(value).ok_or(())
    }
}
