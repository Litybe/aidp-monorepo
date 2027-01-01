/// HTTP method a webhook action can send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Post,
    Put,
}

impl HttpMethod {
    /// Reads a configured method, any case; none means `POST`.
    pub fn parse(method: Option<&str>) -> Option<Self> {
        match method {
            None | Some("") => Some(Self::Post),
            Some(name) if name.eq_ignore_ascii_case("post") => Some(Self::Post),
            Some(name) if name.eq_ignore_ascii_case("put") => Some(Self::Put),
            Some(_) => None,
        }
    }
}
