//! Shared numeric episode identities in WhyToon and Toonjai. Apache-2.0.
use crate::{SITE, reader::*};

pub(crate) fn linked(q: &str) -> Option<&str> {
    let bare = SITE.strip_prefix("https://")?;
    q.strip_prefix("https://")?.trim_start_matches("www.").strip_prefix(bare)?.strip_prefix('/')
}

pub(crate) fn query<'a>(args: &'a str, key: &str) -> ResultOf<Option<std::borrow::Cow<'a, str>>> {
    let mut values = args.split('&').filter_map(|p| p.split_once('='))
        .filter_map(|(name, value)| (name == key).then_some(value));
    let Some(value) = values.next() else { return Ok(None); };
    if values.next().is_some() { return Err(DENIED.into()); }
    if !value.contains(['%', '+']) { return Ok(Some(value.into())); }
    let mut decoded = vec![];
    let mut bytes = value.bytes();
    while let Some(byte) = bytes.next() {
        decoded.push(match byte {
            b'+' => b' ',
            b'%' => {
                let hi = char::from(bytes.next().ok_or(BAD)?).to_digit(16).ok_or(BAD)?;
                let lo = char::from(bytes.next().ok_or(BAD)?).to_digit(16).ok_or(BAD)?;
                (hi * 16 + lo) as u8
            }
            b => b,
        });
    }
    let text = String::from_utf8(decoded).map_err(|_| BAD)?;
    if text.chars().any(char::is_control) { return Err(DENIED.into()); }
    Ok(Some(text.into()))
}

pub(crate) fn index(path: &str, episodes: &Value, vip: bool) -> ResultOf<ChapterPage> {
    let mut rows = vec![];
    for row in array(episodes)? {
        if vip && row.get("premium").is_some_and(|v| v.as_bool() != Some(false)) {
            continue;
        }
        let number = row["no"].as_f64().ok_or(BAD)?;
        if !(0.0..=10_000_000.0).contains(&number) { return Err(BAD.into()); }
        let id = number.to_string();
        let mut label = format!("ตอนที่ {id}");
        if let Some(name) = row["name"].as_str().map(str::trim).filter(|s| !s.is_empty() && *s != label) {
            label.push_str(if vip { " • " } else { " " });
            label.push_str(name);
        }
        let date = row["publishedAt"].as_str().unwrap_or_default();
        rows.push((number, chapter(path, &id, &label, Some(number as f32))?, date.to_owned()));
    }
    rows.sort_by(|a,b| b.0.total_cmp(&a.0));
    let (mut chapters, dates): (Vec<_>, Vec<_>) = rows.into_iter().map(|(_, item, date)| (item, date)).unzip();
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage { chapters, has_next_page: false })
}
