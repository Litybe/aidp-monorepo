use super::*;

#[test]
fn adding_counters_keeps_each_kind_apart_and_the_total_takes_all_four() {
    let mut counted = TokenUsage {
        input: 1,
        output: 2,
        cache_creation: 3,
        cache_read: 4,
    };
    counted.add(&TokenUsage {
        input: 10,
        output: 20,
        cache_creation: 30,
        cache_read: 40,
    });
    assert_eq!(
        counted,
        TokenUsage {
            input: 11,
            output: 22,
            cache_creation: 33,
            cache_read: 44,
        }
    );
    assert_eq!(counted.total(), 110);
    assert_eq!(per_million(500_000, 3.0), 1.5);
}
