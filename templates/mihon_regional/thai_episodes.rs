//! Shared numeric episode identities in WhyToon and Toonjai. Apache-2.0.
use crate::{SITE, reader::*};

pub(crate) fn linked(q: &str) -> Option<&str> {
    let bare = SITE.strip_prefix("https://")?;
    q.strip_prefix("https://")?.trim_start_matches("www.").strip_prefix(bare)?.strip_prefix('/')
}

pub(crate) fn query<'a>(args: &'a str, key: &str) -> Option<&'a str> {
    args.split('&').filter_map(|part| part.split_once('=')).find(|(name, _)| *name == key).map(|(_, value)| value)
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
        rows.push((number, chapter(path, &id, &label, Some(number as f32))?));
    }
    rows.sort_by(|a,b| b.0.total_cmp(&a.0));
    Ok(ChapterPage { chapters: rows.into_iter().map(|(_, item)| item).collect(), has_next_page: false })
}
