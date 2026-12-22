//! Where a session's elements (files, images, links, attachments) are read from.

pub const PATH_KEYS: &[&str] = &["file_path", "path", "notebook_path"];
pub const URL_KEY: &str = "url";
pub const DIRECTORY_TOOLS: &[&str] = &["Grep", "Glob", "LS", "ls", "search_files", "list_dir"];
pub const URL_SCHEMES: &[&str] = &["https://", "http://"];
pub const URL_TRAILING: &[char] = &['.', ',', ';', ':', ')', ']', '>', '"', '\'', '`', '*'];
pub const EVENT_KIND_KEY: &str = "kind";
pub const EVENT_TEXT_KEY: &str = "text";
pub const EVENT_PATH_KEY: &str = "path";
pub const EVENT_INPUT_KEY: &str = "input";
pub const EVENT_NAME_KEY: &str = "name";
pub const EVENT_TIME_KEY: &str = "ts";
pub const MARKDOWN_LINK_OPEN: &str = "](";
pub const KIND_IMAGE_EVENT: &str = "image";
pub const MAX_ELEMENTS: usize = 200;
pub const UPLOADS_SUFFIX: &str = "uploads";
/// Heading of the uploaded paths in a message, as Studio writes it for a reply.
pub const UPLOADED_FILES_HEADING: &str = "Fichiers joints :";
/// Prompt of a first message made of images only: a session needs a text to be titled and resumed.
pub const IMAGES_ONLY_PROMPT: &str = "Image jointe.";
