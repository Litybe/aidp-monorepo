use super::*;

#[test]
fn a_refused_reply_is_an_invalid_input_and_a_bad_file_a_configuration_failure() {
    let reply = AgentError::InvalidReply("stale".to_string());
    assert_eq!(reply.kind(), ErrorKind::Invalid);
    assert_eq!(reply.config_message(), None);
    assert_eq!(reply.to_string(), "invalid providers config: stale");
    let config = AgentError::Config("bad".to_string());
    assert_eq!(config.kind(), ErrorKind::Config);
    assert_eq!(config.config_message().as_deref(), Some("bad"));
}
