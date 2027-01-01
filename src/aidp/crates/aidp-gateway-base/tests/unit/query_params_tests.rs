use super::*;

const KEY: &str = "refresh";

fn query(value: &str) -> HashMap<String, String> {
    HashMap::from([(KEY.to_string(), value.to_string())])
}

#[test]
fn a_flag_reads_the_same_words_for_every_key() {
    for on in ["1", "true", "TRUE"] {
        assert!(flag_param(&query(on), KEY, false), "{on}");
    }
    for off in ["0", "false", "False"] {
        assert!(!flag_param(&query(off), KEY, true), "{off}");
    }
    for other in ["", "maybe"] {
        assert!(flag_param(&query(other), KEY, true), "{other}");
        assert!(!flag_param(&query(other), KEY, false), "{other}");
    }
    assert!(flag_param(&HashMap::new(), KEY, true));
}
