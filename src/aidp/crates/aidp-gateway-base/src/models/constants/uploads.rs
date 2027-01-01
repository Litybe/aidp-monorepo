/// Most decoded bytes of an uploaded file.
pub const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024;

/// Body limit of the routes that carry base64 files: the largest upload plus its JSON envelope.
pub const MAX_UPLOAD_BODY_BYTES: usize = MAX_UPLOAD_BYTES.div_ceil(3) * 4 + 64 * 1024;
