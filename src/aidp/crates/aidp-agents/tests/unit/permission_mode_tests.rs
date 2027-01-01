use super::*;

const WIRE_STRINGS: [&str; 6] = [
    "ask",
    "accept_edits",
    "plan",
    "bypass",
    "deny_unlisted",
    "auto",
];
const LEGACY_STRINGS: [&str; 6] = [
    "default",
    "acceptEdits",
    "plan",
    "bypassPermissions",
    "dontAsk",
    "auto",
];
const UNKNOWN_MODE: &str = "yolo";

/// Every mode round-trips through its wire string, in the HTTP and DB vocabulary.
#[test]
fn parse_accepts_exactly_the_wire_strings() {
    for (mode, wire) in PermissionMode::ALL.into_iter().zip(WIRE_STRINGS) {
        assert_eq!(mode.as_wire_str(), wire);
        assert_eq!(PermissionMode::parse(wire), Some(mode));
        assert_eq!(serde_json::to_value(mode).unwrap(), wire);
    }
    assert_eq!(PermissionMode::parse(UNKNOWN_MODE), None);
}

/// Each legacy spelling parses and deserializes to its mode, which then emits the neutral name.
#[test]
fn legacy_strings_are_accepted_as_aliases() {
    for (mode, legacy) in PermissionMode::ALL.into_iter().zip(LEGACY_STRINGS) {
        assert_eq!(mode.legacy_wire_str(), legacy);
        assert_eq!(PermissionMode::parse(legacy), Some(mode));
        let parsed: PermissionMode = serde_json::from_value(legacy.into()).unwrap();
        assert_eq!(parsed, mode);
    }
}

/// The list fronts and refusals read misses no mode.
#[test]
fn the_offered_list_holds_every_mode() {
    for mode in PermissionMode::ALL {
        assert!(PermissionMode::OFFERED.contains(&mode), "{mode:?}");
    }
}

/// The CLI help of `--permission-mode` names every spelling a launch accepts.
#[test]
fn the_help_text_names_every_spelling() {
    for mode in PermissionMode::ALL {
        for spelling in [mode.as_wire_str(), mode.legacy_wire_str()] {
            assert!(wire::PERMISSION_MODE_HELP.contains(spelling), "{spelling}");
        }
    }
}

/// Only a non-headless default or acceptEdits asks; a headless dontAsk refuses.
#[test]
fn policy_follows_the_mode_and_the_headless_flag() {
    let expected = [
        (PermissionMode::Default, false, PermissionPolicy::Default),
        (PermissionMode::Default, true, PermissionPolicy::Headless),
        (
            PermissionMode::AcceptEdits,
            false,
            PermissionPolicy::Default,
        ),
        (
            PermissionMode::AcceptEdits,
            true,
            PermissionPolicy::Headless,
        ),
        (PermissionMode::Plan, true, PermissionPolicy::Plan),
        (PermissionMode::Bypass, true, PermissionPolicy::Bypass),
        (PermissionMode::Auto, false, PermissionPolicy::Bypass),
        (PermissionMode::DontAsk, false, PermissionPolicy::Bypass),
        (PermissionMode::DontAsk, true, PermissionPolicy::Headless),
    ];
    for (mode, headless, policy) in expected {
        assert_eq!(
            mode.policy(headless),
            policy,
            "{mode:?} headless={headless}"
        );
    }
}

/// A headless launch without a mode, or with `default`, runs `dontAsk`.
#[test]
fn headless_defaults_to_dont_ask() {
    assert_eq!(PermissionMode::headless(None), PermissionMode::DontAsk);
    assert_eq!(
        PermissionMode::headless(Some(PermissionMode::Default)),
        PermissionMode::DontAsk
    );
    assert_eq!(
        PermissionMode::headless(Some(PermissionMode::Plan)),
        PermissionMode::Plan
    );
}
