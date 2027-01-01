use super::*;

fn lookup(name: &str) -> Option<String> {
    (name == "SET").then(|| "v".to_string())
}

#[test]
fn a_switch_is_on_for_the_four_documented_values_only() {
    for on in ["1", "true", "TRUE", " yes ", "On"] {
        assert!(is_enabled(on), "{on}");
    }
    for off in ["", "0", "false", "no", "off", "2"] {
        assert!(!is_enabled(off), "{off}");
    }
}

#[test]
fn references_are_replaced_by_their_value_then_their_default() {
    assert_eq!(
        expand("a ${SET} ${UNSET:-d} ${SET:-d} ${broken", &lookup),
        Ok("a v d v ${broken".to_string())
    );
    assert_eq!(
        expand("${ONE}/${SET}/${TWO}", &lookup),
        Err(vec!["ONE".to_string(), "TWO".to_string()])
    );
    assert_eq!(
        references("${A} ${B:-x} ${C").collect::<Vec<_>>(),
        [("A", None), ("B", Some("x"))]
    );
    assert!(has_unclosed_reference("${A} ${C"));
    assert!(!has_unclosed_reference("${A} }"));
}

#[test]
fn dotenv_lines_lose_their_quotes_and_comments() {
    let text = "# A=1\r\n  B = \"two\" \r\nC='three=3'\nnoise\n";
    let values = parse_dotenv(text);
    assert_eq!(
        values.into_iter().collect::<Vec<_>>(),
        [
            ("B".to_string(), "two".to_string()),
            ("C".to_string(), "three=3".to_string())
        ]
    );
}
