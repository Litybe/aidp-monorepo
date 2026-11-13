//! fr-FR formatters (ports of `lib/format.ts`). Dates are UTC (no timezone database, no dependency).
use std::time::{SystemTime, UNIX_EPOCH};

const NNBSP: char = '\u{202f}';
const NBSP: char = '\u{a0}';

pub fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}

/// `1 234 567` (narrow no-break space groups).
pub fn int(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(NNBSP);
        }
        out.push(c);
    }
    if n < 0 {
        out.insert(0, '-');
    }
    out
}

/// `1 234,5`: at most `max_decimals`, trailing zeros dropped.
pub fn number(n: f64, max_decimals: usize) -> String {
    if !n.is_finite() {
        return "—".into();
    }
    let s = format!("{:.*}", max_decimals, n.abs());
    let (whole, frac) = s.split_once('.').unwrap_or((&s, ""));
    let frac = frac.trim_end_matches('0');
    let sign = if n < 0.0 && (whole != "0" || !frac.is_empty()) {
        "-"
    } else {
        ""
    };
    let whole = int(whole.parse().unwrap_or(0));
    if frac.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole},{frac}")
    }
}

/// `1 234,56 $US`.
pub fn usd(v: f64) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    let s = format!("{:.2}", v.abs());
    let (whole, frac) = s.split_once('.').unwrap_or((&s, "00"));
    format!(
        "{}{},{frac}{NBSP}$US",
        if v < 0.0 { "-" } else { "" },
        int(whole.parse().unwrap_or(0))
    )
}

/// `12,3 k tok`, `1,2 M tok`.
pub fn tokens(n: f64) -> String {
    let (v, unit) = if n >= 1e6 {
        (n / 1e6, " M")
    } else if n >= 1e3 {
        (n / 1e3, " k")
    } else {
        (n, "")
    };
    format!("{}{unit} tok", number(v, 1))
}

/// `512 o`, `1,5 Ko`, `3,2 Mo`.
pub fn bytes(b: u64) -> String {
    match b {
        0..=1023 => format!("{b} o"),
        1024..=1_048_575 => format!("{} Ko", number(b as f64 / 1024.0, 1)),
        _ => format!("{} Mo", number(b as f64 / 1_048_576.0, 1)),
    }
}

/// `< 1 min`, `3 min`, `1 h 05`, `2 j 4 h`: coarse on purpose. Empty when invalid.
pub fn duration(ms: f64) -> String {
    if !ms.is_finite() || ms < 0.0 {
        return String::new();
    }
    let minutes = (ms / 60_000.0) as u64;
    match minutes {
        0 => "< 1 min".into(),
        1..=59 => format!("{minutes} min"),
        _ if minutes < 1440 => format!("{} h {:02}", minutes / 60, minutes % 60),
        _ => format!("{} j {} h", minutes / 1440, (minutes / 60) % 24),
    }
}

/// `8,4 s`, `2 min 5 s`.
pub fn duration_precise(ms: f64) -> String {
    if ms < 60_000.0 {
        format!("{} s", number(ms / 1000.0, 1))
    } else {
        format!(
            "{} min {} s",
            (ms / 60_000.0) as u64,
            ((ms % 60_000.0) / 1000.0).round() as u64
        )
    }
}

/// `il y a 3 min`, `dans 2 h`, `à l'instant`.
pub fn relative(then_ms: f64, now: f64) -> String {
    let diff = now - then_ms;
    let d = duration(diff.abs());
    if d.is_empty() || diff.abs() < 60_000.0 {
        return "à l'instant".into();
    }
    if diff >= 0.0 {
        format!("il y a {d}")
    } else {
        format!("dans {d}")
    }
}

/// RFC 3339 (`2026-11-13T10:00:00.5+01:00`) → UNIX ms.
pub fn parse_rfc3339(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    let num = |a: usize, n: usize| s.get(a..a + n)?.parse::<i64>().ok();
    if b.len() < 19
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't' | b' ')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let (y, mo, d, h, mi, sec) = (
        num(0, 4)?,
        num(5, 2)?,
        num(8, 2)?,
        num(11, 2)?,
        num(14, 2)?,
        num(17, 2)?,
    );
    let mut i = 19;
    let mut frac_ms = 0.0;
    if b.get(i) == Some(&b'.') {
        let start = i + 1;
        i = start;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        frac_ms = format!("0.{}", &s[start..i]).parse::<f64>().ok()? * 1000.0;
    }
    let offset_min = match b.get(i) {
        None | Some(b'Z' | b'z') => 0,
        Some(c @ (b'+' | b'-')) => {
            let v = num(i + 1, 2)? * 60 + num(i + 4, 2).unwrap_or(0);
            if *c == b'-' {
                -v
            } else {
                v
            }
        }
        _ => return None,
    };
    let days = days_from_civil(y, mo, d);
    Some(((days * 86_400 + h * 3600 + mi * 60 + sec - offset_min * 60) * 1000) as f64 + frac_ms)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// `13/11/2026 10:05` (UTC).
pub fn datetime(ms: f64) -> String {
    if !ms.is_finite() {
        return "—".into();
    }
    let secs = (ms / 1000.0).floor() as i64;
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400);
    format!("{d:02}/{m:02}/{y} {:02}:{:02}", t / 3600, (t % 3600) / 60)
}

/// ISO string → `datetime`, `—` when absent or unreadable.
pub fn datetime_iso(s: Option<&str>) -> String {
    s.and_then(parse_rfc3339).map_or("—".into(), datetime)
}

/// Elapsed between two ISO instants (`end` defaults to `now`); empty when `start` is unknown.
pub fn elapsed(start: Option<&str>, end: Option<&str>, now: f64) -> String {
    let Some(from) = start.and_then(parse_rfc3339) else {
        return String::new();
    };
    let to = end.map_or(Some(now), parse_rfc3339);
    to.map_or(String::new(), |to| duration(to - from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(int(1234567), "1\u{202f}234\u{202f}567");
        assert_eq!(int(-12), "-12");
        assert_eq!(number(1234.5, 2), "1\u{202f}234,5");
        assert_eq!(number(3.0, 2), "3");
        assert_eq!(number(-0.001, 2), "0");
        assert_eq!(usd(1234.567), "1\u{202f}234,57\u{a0}$US");
        assert_eq!(usd(-0.5), "-0,50\u{a0}$US");
        assert_eq!(tokens(12_300.0), "12,3 k tok");
        assert_eq!(tokens(1_200_000.0), "1,2 M tok");
        assert_eq!(bytes(1536), "1,5 Ko");
    }

    #[test]
    fn durations() {
        assert_eq!(duration(30_000.0), "< 1 min");
        assert_eq!(duration(3.0 * 60_000.0), "3 min");
        assert_eq!(duration(65.0 * 60_000.0), "1 h 05");
        assert_eq!(duration((2 * 1440 + 4 * 60) as f64 * 60_000.0), "2 j 4 h");
        assert_eq!(duration(-1.0), "");
        assert_eq!(duration_precise(8400.0), "8,4 s");
        assert_eq!(duration_precise(125_000.0), "2 min 5 s");
    }

    #[test]
    fn dates() {
        assert_eq!(parse_rfc3339("1970-01-01T00:00:00Z"), Some(0.0));
        assert_eq!(
            parse_rfc3339("2026-11-13T10:00:00.5+01:00"),
            Some(parse_rfc3339("2026-11-13T09:00:00Z").unwrap() + 500.0)
        );
        assert_eq!(parse_rfc3339("garbage"), None);
        assert_eq!(
            datetime(parse_rfc3339("2026-11-13T10:05:59Z").unwrap()),
            "13/11/2026 10:05"
        );
        let now = parse_rfc3339("2026-11-13T10:00:00Z").unwrap();
        assert_eq!(relative(now - 3.0 * 60_000.0, now), "il y a 3 min");
        assert_eq!(relative(now + 2.0 * 3_600_000.0, now), "dans 2 h 00");
        assert_eq!(relative(now - 5_000.0, now), "à l'instant");
        assert_eq!(elapsed(Some("2026-11-13T09:00:00Z"), None, now), "1 h 00");
    }
}
