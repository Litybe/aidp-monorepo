use super::*;
use chrono::TimeZone;

#[test]
fn weekday_morning() {
    let s = parse("0 8 * * 1-5").unwrap();
    let from = Local.with_ymd_and_hms(2026, 9, 4, 9, 0, 0).unwrap(); // Friday 09:00
    let next = s.next_after(from).unwrap();
    assert_eq!(
        (
            next.weekday().num_days_from_sunday(),
            next.hour(),
            next.minute()
        ),
        (1, 8, 0)
    ); // Monday 08:00
}

#[test]
fn steps_and_lists() {
    let s = parse("*/15 9,17 * * *").unwrap();
    let from = Local.with_ymd_and_hms(2026, 9, 4, 9, 20, 0).unwrap();
    let next = s.next_after(from).unwrap();
    assert_eq!((next.hour(), next.minute()), (9, 30));
}

#[test]
fn seven_is_sunday_inside_ranges_and_steps() {
    let days = |expr: &str| parse(expr).unwrap().dow;
    assert_eq!(days("0 8 * * 1-7"), [true; 7]);
    assert_eq!(
        days("0 8 * * 5-7"),
        [true, false, false, false, false, true, true]
    );
    assert_eq!(
        days("0 8 * * */7"),
        [true, false, false, false, false, false, false]
    );
}

#[test]
fn rejects_garbage() {
    assert!(parse("60 * * * *").is_err());
    assert!(parse("* * *").is_err());
}
