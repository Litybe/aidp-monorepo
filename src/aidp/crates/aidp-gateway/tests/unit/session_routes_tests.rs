use super::refused_reply;
use aidp_agents::models::enums::agent_error::AgentError;
use aidp_gateway_base::models::api_error::ApiError;

#[test]
fn a_reply_to_an_unknown_question_is_a_bad_request_with_the_provider_words() {
    let refused = refused_reply(AgentError::NotFound("unknown question".into()).into());

    let api = ApiError::from(refused);

    assert_eq!(api.reply().0, 400);
    assert_eq!(api.message, "unknown question");
}
