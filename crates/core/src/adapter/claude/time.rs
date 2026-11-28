//! The log's ISO-8601 timestamps ("2026-11-24T15:14:19.928Z") as milliseconds.
//! Durations come from log timestamps only, never from the wall clock.

/// Milliseconds since 1970-01-01 UTC, or `None` when the text is not a timestamp.
pub fn parse_ms(ts: &str) -> Option<i64> {
    let b = ts.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b' ') {
        return None;
    }
    let num = |from: usize, to: usize| ts.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hour, minute, second) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let (millis, rest) = fraction(&ts[19..]);
    let offset = offset_minutes(rest)?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second - offset * 60;
    Some(seconds * 1_000 + millis)
}

/// Milliseconds from `start` to `end`, never negative; `None` if either is unreadable.
pub fn duration_ms(start: Option<&str>, end: Option<&str>) -> Option<u64> {
    let (start, end) = (parse_ms(start?)?, parse_ms(end?)?);
    Some((end - start).max(0) as u64)
}

/// The fractional seconds (as milliseconds) and what follows them.
fn fraction(s: &str) -> (i64, &str) {
    let Some(digits) = s.strip_prefix('.') else {
        return (0, s);
    };
    let len = digits.bytes().take_while(u8::is_ascii_digit).count();
    let padded = format!("{:0<3}", &digits[..len.min(3)]);
    (padded.parse().unwrap_or(0), &digits[len..])
}

fn offset_minutes(s: &str) -> Option<i64> {
    match s {
        "" | "Z" | "z" => Some(0),
        _ => {
            let sign = match s.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let digits: String = s[1..].chars().filter(char::is_ascii_digit).collect();
            if digits.len() != 4 {
                return None;
            }
            let (h, m) = (
                digits[..2].parse::<i64>().ok()?,
                digits[2..].parse::<i64>().ok()?,
            );
            Some(sign * (h * 60 + m))
        }
    }
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_instants() {
        assert_eq!(parse_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_ms("2000-03-01T00:00:00.5Z"), Some(951_868_800_500));
        assert_eq!(
            parse_ms("2026-11-24T15:14:19.928Z"),
            Some(1_795_533_259_928)
        );
        assert_eq!(
            parse_ms("2026-11-24T16:14:19.928+01:00"),
            parse_ms("2026-11-24T15:14:19.928Z")
        );
    }

    #[test]
    fn junk_is_none() {
        for junk in [
            "",
            "yesterday",
            "2026-13-01T00:00:00Z",
            "2026-11-24T15:14:19+1",
        ] {
            assert_eq!(parse_ms(junk), None, "{junk}");
        }
    }

    #[test]
    fn durations_are_never_negative() {
        let (a, b) = ("2026-11-24T10:00:02.000Z", "2026-11-24T10:00:03.500Z");
        assert_eq!(duration_ms(Some(a), Some(b)), Some(1_500));
        assert_eq!(duration_ms(Some(b), Some(a)), Some(0));
        assert_eq!(duration_ms(None, Some(a)), None);
    }
}
