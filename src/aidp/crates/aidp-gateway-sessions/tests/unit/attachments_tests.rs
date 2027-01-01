use super::*;
use aidp_gateway_base::models::enums::{api_status::ApiStatus, image_media_type::ImageMediaType};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::json;

const PNG_WIRE_TYPE: &str = "image/png";
const UNKNOWN_WIRE_TYPE: &str = "application/pdf";
const SMALL_IMAGE_BYTES: usize = 200 * 1024;

fn attachment(media_type: ImageMediaType, bytes: usize) -> Attachment {
    Attachment {
        media_type,
        data_base64: STANDARD.encode(vec![7u8; bytes]),
    }
}

#[test]
fn accepts_small_png_and_builds_the_image() {
    let blocks = validate_and_build(&[attachment(ImageMediaType::Png, SMALL_IMAGE_BYTES)]).unwrap();
    assert_eq!(blocks[0].media_type, PNG_WIRE_TYPE);
    assert!(!blocks[0].data_base64.is_empty());
}

#[test]
fn accepts_exactly_the_size_limit() {
    assert!(validate_and_build(&[attachment(ImageMediaType::Png, MAX_DECODED_BYTES)]).is_ok());
}

#[test]
fn rejects_one_byte_over_the_limit() {
    let error =
        validate_and_build(&[attachment(ImageMediaType::Png, MAX_DECODED_BYTES + 1)]).unwrap_err();
    assert_eq!(error.status, ApiStatus::BadRequest);
    assert!(error.message.contains("attachments[0]"));
}

#[test]
fn rejects_unknown_media_type_naming_the_index() {
    let values = [
        json!({"mediaType": PNG_WIRE_TYPE, "dataBase64": "AAAA"}),
        json!({"mediaType": UNKNOWN_WIRE_TYPE, "dataBase64": "AAAA"}),
    ];
    let error = parse_attachments(&values).unwrap_err();
    assert_eq!(error.status, ApiStatus::BadRequest);
    assert_eq!(error.message, "attachments[1]: unsupported mediaType");
}

#[test]
fn rejects_invalid_base64() {
    let invalid = Attachment {
        media_type: ImageMediaType::Png,
        data_base64: "!!not base64!!".to_string(),
    };
    let error = validate_and_build(&[invalid]).unwrap_err();
    assert_eq!(error.status, ApiStatus::BadRequest);
}

#[test]
fn a_missing_field_is_named_instead_of_the_media_type() {
    let error = parse_attachments(&[json!({"mediaType": PNG_WIRE_TYPE})]).unwrap_err();
    assert_eq!(error.message, "attachments[0]: missing field `dataBase64`");
}
