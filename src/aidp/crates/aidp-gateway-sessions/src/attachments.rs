use serde_json::Value;

use crate::bounded_base64::{decode_base64_bounded, Base64Refusal};
use aidp_agents::AgentImage;
use aidp_gateway_base::models::enums::{api_status::ApiStatus, image_media_type::ImageMediaType};
use aidp_gateway_base::models::{api_error::ApiError, attachment::Attachment};

const MAX_DECODED_BYTES: usize = 5 * 1024 * 1024;

/// Validate each attachment and build the images to send with a message.
/// A failure is a 400 naming the offending index.
pub fn validate_and_build(attachments: &[Attachment]) -> Result<Vec<AgentImage>, ApiError> {
    attachments
        .iter()
        .enumerate()
        .map(|(index, attachment)| build_block(index, attachment))
        .collect()
}

fn build_block(index: usize, attachment: &Attachment) -> Result<AgentImage, ApiError> {
    decode_base64_bounded(&attachment.data_base64, MAX_DECODED_BYTES).map_err(|refusal| {
        match refusal {
            Base64Refusal::Invalid => rejection(index, &refusal.to_string()),
            Base64Refusal::TooLarge => {
                rejection(index, &format!("image exceeds {MAX_DECODED_BYTES} bytes"))
            }
        }
    })?;
    Ok(AgentImage {
        media_type: attachment.media_type.as_str().to_string(),
        data_base64: attachment.data_base64.clone(),
    })
}

/// Deserialize a JSON array of attachments; an unknown mediaType is a 400 naming its index.
pub fn parse_attachments(values: &[Value]) -> Result<Vec<Attachment>, ApiError> {
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            serde_json::from_value(value.clone()).map_err(|error| {
                if names_unknown_media_type(value) {
                    rejection(index, "unsupported mediaType")
                } else {
                    rejection(index, &error.to_string())
                }
            })
        })
        .collect()
}

fn names_unknown_media_type(value: &Value) -> bool {
    value.get("mediaType").is_some_and(|name| {
        name.is_string() && serde_json::from_value::<ImageMediaType>(name.clone()).is_err()
    })
}

fn rejection(index: usize, detail: &str) -> ApiError {
    ApiError {
        status: ApiStatus::BadRequest,
        message: format!("attachments[{index}]: {detail}"),
    }
}

#[cfg(test)]
#[path = "../tests/unit/attachments_tests.rs"]
mod attachments_tests;
