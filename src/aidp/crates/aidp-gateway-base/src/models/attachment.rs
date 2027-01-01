use serde::{Deserialize, Serialize};

use crate::models::enums::image_media_type::ImageMediaType;

/// One image attached to a first message or a reply, as sent by the client.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    #[serde(rename = "mediaType")]
    pub media_type: ImageMediaType,
    #[serde(rename = "dataBase64")]
    pub data_base64: String,
}
