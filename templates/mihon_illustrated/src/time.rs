//! Read publication times and the origin's HTTP date without a guest clock.
//! Reject malformed or ambiguous times. Site restrictions are checked separately.
use super::*;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn integer(s: &str) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}
fn days_before(year: i64) -> i64 {
    let y = year - 1;
    365 * y + y / 4 - y / 100 + y / 400
}
fn lengths(year: i64) -> [i64; 12] {
    [
        31,
        28 + i64::from(year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ]
}
fn days(year: i64, month: usize, day: i64) -> Option<i64> {
    if !(1600..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let months = lengths(year);
    if day < 1 || day > months[month - 1] {
        return None;
    }
    Some(days_before(year) - days_before(1970) + months[..month - 1].iter().sum::<i64>() + day - 1)
}
fn offset(zone: &str) -> Option<i64> {
    if matches!(zone, "Z" | "GMT" | "UTC") {
        return Some(0);
    }
    let sign = match zone.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let zone = zone[1..].replace(':', "");
    if zone.len() != 4 {
        return None;
    }
    let h = integer(zone.get(..2)?)?;
    let m = integer(zone.get(2..)?)?;
    if h > 23 || m > 59 {
        return None;
    }
    Some(sign * (h * 60 + m) * 60)
}
fn clock(day: i64, s: &str, zone: &str) -> Option<i64> {
    let mut parts = s.split(':');
    let hour = integer(parts.next()?)?;
    let minute = integer(parts.next()?)?;
    let sec = parts.next()?;
    let (seconds, frac) = sec.split_once('.').unwrap_or((sec, ""));
    let second = integer(seconds)?;
    if hour > 23
        || minute > 59
        || second > 59
        || parts.next().is_some()
        || !frac.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let ms = integer(format!("{frac}000").get(..3)?)?;
    Some((day * 86400 + hour * 3600 + minute * 60 + second - offset(zone)?) * 1000 + ms)
}
pub fn timestamp(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    if raw.len() > 64 || !raw.is_ascii() {
        return None;
    }
    if let Some((_, date)) = raw.split_once(", ") {
        let mut parts = date.split_whitespace();
        let d = integer(parts.next()?)?;
        let name = parts.next()?;
        let month = MONTHS.iter().position(|m| *m == name)? + 1;
        let year = integer(parts.next()?)?;
        let t = parts.next()?;
        let z = parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        return clock(days(year, month, d)?, t, z);
    }
    let (date, t) = raw.split_once('T')?;
    let mut fields = date.split('-');
    let year = integer(fields.next()?)?;
    let month = integer(fields.next()?)?.try_into().ok()?;
    let day = integer(fields.next()?)?;
    if fields.next().is_some() {
        return None;
    }
    let (t, zone) = t.split_at(t.find(['+', '-', 'Z'])?);
    clock(days(year, month, day)?, t, zone)
}
pub fn origin_date(response: &HostHttpResponse) -> ResultOf<i64> {
    response
        .headers
        .iter()
        .find(|v| v.0.eq_ignore_ascii_case("Date"))
        .and_then(|v| timestamp(v.1))
        .ok_or_else(|| INVALID.into())
}

// Relative ages use the server's Date value, never a guest clock.
pub fn age(now: i64, s: &str) -> Option<i64> {
    let mut parts = s.split_whitespace();
    let amount = integer(parts.next()?)?;
    let seconds = match parts.next()?.trim_end_matches('s') {
        "second" | "sec" => 1,
        "minute" | "min" => 60,
        "hour" => 3600,
        "day" => 86400,
        "week" => 604800,
        "month" => 2592000,
        "year" => 31536000,
        _ => return None,
    };
    now.checked_sub(amount.checked_mul(seconds * 1000i64)?)
}

pub fn month_day_year(s: &str) -> Option<i64> {
    let mut fields = s.split_whitespace();
    let month = fields.next()?.get(..3)?;
    let day = fields.next()?.trim_end_matches(',');
    let year = fields.next()?.trim_end_matches(',');
    timestamp(&format!("Date, {day} {month} {year} 00:00:00 GMT"))
}

// WP after= is exclusive. Include the marker at the start of the chapter.
pub fn wp_before(timestamp_ms: i64) -> Option<String> {
    let seconds = timestamp_ms.div_euclid(1000).checked_sub(1)?;
    let day = seconds.div_euclid(86400);
    let time = seconds.rem_euclid(86400);
    let mut year = 1970 + day.div_euclid(365);
    if !(1500..=10100).contains(&year) {
        return None;
    }
    while days_before(year) - days_before(1970) > day {
        year -= 1;
    }
    while days_before(year + 1) - days_before(1970) <= day {
        year += 1;
    }
    if !(1600..=9999).contains(&year) {
        return None;
    }
    let mut left = day - days_before(year) + days_before(1970);
    for (i, size) in lengths(year).into_iter().enumerate() {
        if left < size {
            let mut out = format!(
                "{year}-{:02}-{:02}T{:02}:{:02}",
                i + 1,
                left + 1,
                time / 3600,
                time / 60 % 60
            );
            if time % 60 != 0 {
                out.push_str(&format!(":{:02}", time % 60));
            }
            return Some(out);
        }
        left -= size;
    }
    None
}
