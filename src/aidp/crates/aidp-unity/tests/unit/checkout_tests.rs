use super::*;

#[test]
fn each_rule_keeps_its_own_editor_noise() {
    for (path, ready, sync) in [
        ("ProjectSettings/TimeManager.asset", true, true),
        ("ProjectSettings/Packages/x/Settings.asset", true, false),
        ("Packages/packages-lock.json", false, true),
        ("Assets/ProjectSettings/a.asset", false, false),
        ("ProjectSettings/ProjectVersion.txt", false, false),
    ] {
        assert_eq!(is_editor_noise(path, CheckoutRule::Ready), ready, "{path}");
        assert_eq!(is_editor_noise(path, CheckoutRule::Sync), sync, "{path}");
    }
}
