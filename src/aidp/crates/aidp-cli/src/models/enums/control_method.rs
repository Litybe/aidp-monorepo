aidp_util::string_enum! {
    /// HTTP method of a call of the control server.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
    pub enum ControlMethod {
        Get = "GET",
        Post = "POST",
    }
}
