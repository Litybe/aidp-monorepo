use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Why a ticket skipped its run: a delivered PR was found for it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum AdoptionReason {
        Adopted = "adopted",
        AdoptedMerged = "adopted-merged",
        Adopt = "adopt",
    }
}
