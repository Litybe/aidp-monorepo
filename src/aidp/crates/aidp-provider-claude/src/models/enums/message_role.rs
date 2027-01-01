use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The `role` field of a stream-json message written to `claude`'s stdin.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum MessageRole {
        /// The message carries content authored by the user.
        User = "user",
    }
}
