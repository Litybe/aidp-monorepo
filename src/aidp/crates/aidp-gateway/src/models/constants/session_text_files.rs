//! Limits and refusals of the text preview route.

pub const MAX_TEXT_BYTES: u64 = 512 * 1024;
pub const AIDP_DIRECTORY: &str = ".aidp";
pub const DENIED_DIRECTORIES: &[&str] = &[".git", ".ssh", AIDP_DIRECTORY, ".hermes", ".gnupg"];
pub const DENIED_NAME_PREFIXES: &[&str] = &[".env", "id_rsa", "id_ed25519", "id_ecdsa"];
pub const DENIED_EXTENSIONS: &[&str] = &["pem", "key", "pfx", "p12"];
pub const NOT_TEXT_REASON: &str = "not a previewable text file";
pub const BINARY_REASON: &str = "file is not valid UTF-8 text";
