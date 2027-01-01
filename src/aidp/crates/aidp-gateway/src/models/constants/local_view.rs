//! Limits, wording and headers of the local view routes.

use std::time::Duration;

pub const URL_PREFIX: &str = aidp_gateway_base::models::constants::local_view::URL_PREFIX;
pub const ROOT_EXTENSIONS: &[&str] = &["html", "htm", "svg"];
pub const HTML_EXTENSIONS: &[&str] = &["html", "htm"];
pub const TOKEN_TTL: Duration = Duration::from_secs(3600);
pub const MAX_TOKENS: usize = 256;
pub const CONTENT_SECURITY_POLICY: &str = "sandbox allow-scripts allow-popups";
/// Added to each page: reports its height, and gives it `hermes.send(prompt)` (or a
/// `data-hermes-send` attribute on a clickable element) to fill the composer of the chat.
pub const PAGE_SCRIPT: &str = r#"<script>(function(){window.hermes={send:function(prompt){parent.postMessage({type:"aidp-local-view-send",prompt:String(prompt)},"*")}};addEventListener("click",function(event){var element=event.target.closest&&event.target.closest("[data-hermes-send]");if(element)hermes.send(element.getAttribute("data-hermes-send"))});var send=function(){parent.postMessage({type:"aidp-local-view-height",h:Math.ceil(document.documentElement.getBoundingClientRect().height)},"*")};new ResizeObserver(send).observe(document.documentElement);addEventListener("load",send)})()</script>"#;
pub const NOT_VIEWABLE_REASON: &str = "only .html, .htm and .svg files can be viewed";
pub const INVALID_BODY: &str = "body must be {path}";
pub const NO_FILE: &str = "file not found";
pub const DENIED_FILE: &str = "file is not served";
pub const TOO_LARGE: &str = "file too large";
pub const PERCENT_SAFE: &[u8] = b"-_.~";
