use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The `type` field of a stream-json message exchanged with `claude`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum StreamMessageType {
        /// A status message of `claude`: its init, a compaction.
        System = "system",
        /// A change of the rate-limit windows.
        RateLimitEvent = "rate_limit_event",
        /// A message originating from the user (a prompt, a reply, an answer).
        User = "user",
        /// A message produced by the assistant.
        Assistant = "assistant",
        /// The final result of a turn, carrying usage.
        Result = "result",
        /// A request from `claude` to the host, such as a tool permission.
        ControlRequest = "control_request",
        /// The host's answer to a control request.
        ControlResponse = "control_response",
    }
}
