pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// A random token of 32 hex digits: [`new_id`] without its dashes.
pub fn new_token() -> String {
    new_id().replace('-', "")
}
