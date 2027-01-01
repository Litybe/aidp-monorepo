use super::*;
use aidp_testkit::scripted_runner::ScriptedRunner;

#[test]
fn the_injected_runner_follows_to_another_thread() {
    let gh = ScriptedRunner::new().with_default_stdout("reply");
    let runner = with_runner(gh.runner(), OsGhRunner::new);
    let reply = std::thread::scope(|scope| {
        scope
            .spawn(|| runner.run(&["api".to_string()]))
            .join()
            .unwrap()
    });
    assert_eq!(reply.as_deref(), Ok("reply"));
    assert_eq!(gh.argvs().len(), 1);
}
