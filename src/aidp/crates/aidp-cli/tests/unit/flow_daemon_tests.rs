use super::*;

const FORBIDDEN_STATUS: u16 = 403;
const FAILURE_MESSAGE: &str = "HTTP 403: token refused";

/// A 403 is a policy refusal for `flow`, as for `gh`; the message is kept.
#[test]
fn flow_daemon_forbidden_maps_to_policy_refusal() {
    let failure = daemon_failure(
        GatewayHttpError {
            status: FORBIDDEN_STATUS,
            message: FAILURE_MESSAGE.to_string(),
            code: String::new(),
        }
        .into(),
    );
    let typed = failure.downcast_ref::<TypedExit>().unwrap();
    assert_eq!(typed.status, ExitStatus::PolicyRefusal);
    assert_eq!(typed.message, FAILURE_MESSAGE);
}
