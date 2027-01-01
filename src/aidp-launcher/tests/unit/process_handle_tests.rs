use super::{classify_refused_kill, TerminateResult};

#[test]
fn a_refused_kill_of_an_exited_process_is_gone_not_denied() {
    use TerminateResult::*;
    assert_eq!(classify_refused_kill(Denied, || true), Gone);
    assert_eq!(classify_refused_kill(Denied, || false), Denied);
    assert_eq!(classify_refused_kill(Failed(6), || true), Failed(6));
}
