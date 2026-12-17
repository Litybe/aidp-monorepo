use serde::{Deserialize, Serialize};

/// What a session element is: a file the agent touched, an image, a web link or an attachment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum SessionElementKind {
    #[default]
    File,
    Image,
    Web,
    Attachment,
}
