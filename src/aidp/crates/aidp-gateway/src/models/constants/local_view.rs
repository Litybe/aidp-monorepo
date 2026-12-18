//! Limits, wording and headers of the local view routes.

use std::time::Duration;

pub const SEGMENT_LOCAL_VIEW: &str = "local-view";
pub const URL_PREFIX: &str = "/api/local-view/";
pub const ROOT_EXTENSIONS: &[&str] = &["html", "htm", "svg"];
pub const HTML_EXTENSIONS: &[&str] = &["html", "htm"];
pub const TOKEN_TTL: Duration = Duration::from_secs(3600);
pub const MAX_TOKENS: usize = 256;
pub const CONTENT_SECURITY_POLICY: &str = "sandbox allow-scripts allow-popups";
pub const BODY_CLOSE_TAG: &str = "</body>";
pub const HEIGHT_SCRIPT: &str = r#"<script>(function(){var send=function(){parent.postMessage({type:"aidp-local-view-height",h:Math.ceil(document.documentElement.getBoundingClientRect().height)},"*")};new ResizeObserver(send).observe(document.documentElement);addEventListener("load",send)})()</script>"#;
pub const NOT_VIEWABLE_REASON: &str = "only .html, .htm and .svg files can be viewed";
pub const INVALID_BODY: &str = "body must be {path}";
pub const NO_FILE: &str = "file not found";
pub const DENIED_FILE: &str = "file is not served";
pub const TOO_MANY_VIEWS: &str = "too many open local views";
pub const TOO_LARGE: &str = "file too large";
pub const PERCENT_SAFE: &[u8] = b"-_.~";
