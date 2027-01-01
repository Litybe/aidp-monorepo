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
fn an_impossible_date_is_given_up_hour_by_hour() {
    let from = Local.with_ymd_and_hms(2026, 9, 4, 9, 0, 0).unwrap();
    let (next, examined) = parse("0 0 30 2 *").unwrap().search(from);
    assert_eq!(next, None);
    assert!(examined <= 2 * 366 * 24, "{examined} instants examined");
}

#[test]
fn skipping_hours_finds_the_same_minute_as_walking_them() {
    let from = Local.with_ymd_and_hms(2026, 3, 27, 22, 41, 30).unwrap();
    for expr in [
        "*/7 3 * * *",
        "30 2 * * *",
        "0 0 1 * *",
        "15 23 * 4 1",
        "0 12 29 2 *",
    ] {
        let schedule = parse(expr).unwrap();
        let first = from.with_second(0).unwrap() + Duration::minutes(1);
        let walked = (0..366 * 24 * 60)
            .map(|minutes| first + Duration::minutes(minutes))
            .find(|t| schedule.matches(t));
        assert_eq!(schedule.next_after(from), walked, "{expr}");
    }
}

#[test]
fn rejects_garbage() {
    assert!(parse("60 * * * *").is_err());
    assert!(parse("* * *").is_err());
}
