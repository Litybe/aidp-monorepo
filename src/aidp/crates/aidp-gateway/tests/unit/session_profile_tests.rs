use super::*;

const ENV_ENABLED: &str = "1";
const ENV_DISABLED: &str = "0";

fn env_with(value: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(AUTONOMOUS_ENV.to_string(), value.to_string())])
}

#[test]
fn profile_is_autonomous_only_when_env_is_one() {
    assert_eq!(
        SessionProfile::from_env(&env_with(ENV_ENABLED)),
        SessionProfile::Autonomous
    );
    assert_eq!(
        SessionProfile::from_env(&env_with(ENV_DISABLED)),
        SessionProfile::Interactive
    );
    assert_eq!(
        SessionProfile::from_env(&BTreeMap::new()),
        SessionProfile::Interactive
    );
}
