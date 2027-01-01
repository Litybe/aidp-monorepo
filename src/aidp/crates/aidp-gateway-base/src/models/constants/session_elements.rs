//! Where a session's elements (files, images, links, attachments) are read from.

pub const PATH_KEYS: &[&str] = &["file_path", "path", "notebook_path"];
pub const DIRECTORY_TOOLS: &[&str] = &["Grep", "Glob", "LS", "ls", "search_files", "list_dir"];
pub const URL_SCHEMES: &[&str] = &["https://", "http://"];
pub const URL_TRAILING: &[char] = &['.', ',', ';', ':', ')', ']', '>', '"', '\'', '`', '*'];
pub const MARKDOWN_LINK_OPEN: &str = "](";
pub const MAX_ELEMENTS: usize = 200;
pub const UPLOADS_SUFFIX: &str = "uploads";
/// Prompt of a first message made of images only: a session needs a text to be titled and resumed.
pub const IMAGES_ONLY_PROMPT: &str = "Image jointe.";
