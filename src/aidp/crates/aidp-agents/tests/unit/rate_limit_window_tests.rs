use super::*;

const NOW_S: i64 = 1_700_000_000;

#[test]
fn a_window_is_saturated_only_until_its_reset() {
    let window = |resets_at| RateLimitWindow {
        utilization: 0.9,
        resets_at,
    };

    assert!(window(NOW_S + 1).is_saturated(0.9, NOW_S));
    assert!(!window(NOW_S).is_saturated(0.9, NOW_S));
    assert!(!window(NOW_S + 1).is_saturated(0.91, NOW_S));
    assert!(window(0).is_saturated(0.9, NOW_S));
}
