use super::*;

#[test]
fn a_flow_without_extension_waits_the_default() {
    assert_eq!(UnityWaitExtensions::default().multiplier("GH-1"), 1);
}

#[test]
fn an_extension_is_kept_per_flow_and_never_below_one() {
    let extensions = UnityWaitExtensions::default();
    extensions.extend("GH-1", 3);
    extensions.extend("GH-2", 0);
    assert_eq!(extensions.multiplier("GH-1"), 3);
    assert_eq!(extensions.multiplier("GH-2"), 1);
    assert_eq!(extensions.multiplier("GH-3"), 1);
}
