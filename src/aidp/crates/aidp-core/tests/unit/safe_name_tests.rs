use super::*;

#[test]
fn accepts_legitimate_keys_and_services() {
    for value in ["PIXEL-5677", "LOC-1", "aidp-viewer", "unrouted", "a.b-c_d"] {
        assert!(
            check("key", value).is_ok(),
            "`{value}` should be accepted as a key"
        );
        assert!(
            check("service", value).is_ok(),
            "`{value}` should be accepted as a service"
        );
    }
}

#[test]
fn refuses_traversal_and_control_shapes() {
    let refused = [
        "",
        " ",
        ".",
        "..",
        "../..",
        "../../../etc/passwd",
        "a/b",
        "a\\b",
        "_hidden",
        ".state",
        "C:evil",
        "a\nb",
    ];
    for value in refused {
        assert!(
            check("key", value).is_err(),
            "`{value:?}` should be refused as a key"
        );
        assert!(
            check("service", value).is_err(),
            "`{value:?}` should be refused as a service"
        );
    }
}

#[test]
fn error_message_names_the_field_kind_and_value() {
    let err = check("key", "../evil").unwrap_err().to_string();
    assert!(
        err.contains("key"),
        "error should name the field kind: {err}"
    );
    assert!(
        err.contains("../evil"),
        "error should name the offending value: {err}"
    );
}

#[test]
fn refuses_wikilink_and_markdown_breakout_characters() {
    let refused = ["Z]] **bold** [[W", "a[b", "a]b", "a|b", "a#b", "a`b"];
    for value in refused {
        assert!(
            check("key", value).is_err(),
            "`{value}` should be refused as a key"
        );
        assert!(
            check("service", value).is_err(),
            "`{value}` should be refused as a service"
        );
    }
}

#[test]
fn refuses_windows_reserved_device_names() {
    let refused = [
        "CON", "con", "CoN", "PRN", "AUX", "NUL", "COM1", "COM9", "LPT1", "LPT9", "CON.md",
        "nul.txt",
    ];
    for value in refused {
        assert!(
            check("key", value).is_err(),
            "`{value}` should be refused as a key"
        );
        assert!(
            check("service", value).is_err(),
            "`{value}` should be refused as a service"
        );
    }

    let accepted = ["CONSOLE", "COM0", "COM10", "LPT0"];
    for value in accepted {
        assert!(
            check("key", value).is_ok(),
            "`{value}` should be accepted as a key"
        );
        assert!(
            check("service", value).is_ok(),
            "`{value}` should be accepted as a service"
        );
    }
}

#[test]
fn a_refused_name_is_a_typed_error() {
    let error = check("key", "a/b").unwrap_err();
    assert!(error.downcast_ref::<SafeNameError>().is_some());
    assert_eq!(
        error.to_string(),
        "key `a/b` must not contain `/`, `\\` or `:`"
    );
}
