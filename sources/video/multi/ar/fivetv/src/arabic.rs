// SPDX-License-Identifier: Apache-2.0
//! Same-origin Arabic page paths and clear media controls. A localized slug
//! must round-trip to a bounded handle without queries or authority changes.
use crate::Registration;
use omnira_regional_video::{
    media,
    web::{self, Episode, Result, Row, Web},
};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage, templates::playback::Links};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hasher},
};

pub fn blocked(label: &str) -> bool {
    let value = label.to_ascii_lowercase();
    value.contains("18+")
        || value.contains("١٨+")
        || value.contains("للكبار")
        || value.split(|v: char| !v.is_alphanumeric()).any(|w| {
            matches!(
                w,
                "adult"
                    | "nsfw"
                    | "xxx"
                    | "unrated"
                    | "trailer"
                    | "preview"
                    | "promo"
                    | "sample"
                    | "drm"
                    | "إعلان"
                    | "اعلان"
                    | "تريلر"
                    | "اباحي"
                    | "إباحي"
            )
        })
}

pub fn digits(value: &str) -> Option<u32> {
    let text: String = value
        .trim()
        .chars()
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            _ => c,
        })
        .collect();
    if !(1..=6).contains(&text.len()) || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|&n| n > 0)
}

pub fn coordinate(label: &str) -> Option<(u32, u32)> {
    label
        .to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .find_map(|word| {
            let (season, episode) = word.strip_prefix('s')?.split_once('e')?;
            Some((digits(season)?, digits(episode)?))
        })
}

pub fn season(label: &str) -> Option<u32> {
    if let Some(n) = coordinate(label)
        .map(|p| p.0)
        .or_else(|| web::ordinal(label, &["الموسم", "موسم", "Season"]))
    {
        return Some(n);
    }
    if let Some((_, rest)) = label.split_once("الموسم") {
        let mut words = rest.split_whitespace();
        let base = match words.next()? {
            "الأول" | "الاول" | "الحادي" | "الواحد" | "الأولى" | "الاولى" => {
                1
            }
            "الثاني" | "الثانى" | "الثانية" => 2,
            "الثالث" | "الثالثة" => 3,
            "الرابع" | "الرابعة" => 4,
            "الخامس" | "الخامسة" => 5,
            "السادس" | "السادسة" => 6,
            "السابع" | "السابعة" => 7,
            "الثامن" | "الثامنة" => 8,
            "التاسع" | "التاسعة" => 9,
            "العاشر" | "العاشرة" => 10,
            "العشرون" | "العشرين" => 20,
            _ => return None,
        };
        return Some(match words.next() {
            Some("عشر") if base < 10 => 10 + base,
            Some("والعشرين" | "والعشرون") if base < 10 => 20 + base,
            _ => base,
        });
    }
    label
        .to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .find_map(|word| word.strip_prefix('s').and_then(digits))
}

pub fn episode(label: &str) -> Option<u32> {
    coordinate(label)
        .map(|v| v.1)
        .or_else(|| web::ordinal(label, &["الحلقة", "الحلقه", "حلقة", "Episode", "Ep", "Eps"]))
        .filter(|n| (1..=999_999).contains(n))
}

pub fn compatible(a: Option<u32>, b: Option<u32>) -> Result<Option<u32>> {
    if a.is_some() && b.is_some() && a != b {
        return Err(Failure::Stale);
    }
    Ok(a.or(b))
}

fn decoded(raw: &str) -> Result<String> {
    if raw.len() > 768 || raw.contains('+') {
        return Err(Failure::Permission);
    }
    // Only percent-encoded non-ASCII letters are admitted. An escape must
    // never hide an ASCII slash, a dot, a control, a query or another escape.
    for fragment in raw.split('%').skip(1) {
        if fragment
            .get(..2)
            .and_then(|v| u8::from_str_radix(v, 16).ok())
            .is_none_or(|b| b.is_ascii())
        {
            return Err(Failure::Permission);
        }
    }
    let value = web::form_value(raw).ok_or(Failure::Permission)?;
    if blocked(&value) {
        return Err(Failure::Permission);
    }
    Ok(value)
}

fn compact(raw: &str) -> Result<String> {
    let mut key = String::new();
    for c in decoded(raw)?.chars() {
        match c {
            '_' => key.push_str("__"),
            '\u{0600}'..='\u{06ff}' if c.is_alphanumeric() => {
                key.push_str(&format!("_{:02x}", c as u32 - 0x600));
            }
            _ if c.is_ascii() => key.push(c),
            _ => return Err(Failure::Permission),
        }
    }
    web::route(&key)?;
    Ok(key)
}

pub fn route(raw: &str) -> Result<&str> {
    compact(raw)?;
    Ok(raw)
}

pub fn expand(target: &str) -> Result<String> {
    web::route(target)?;
    let mut value = String::new();
    let mut chars = target.chars();
    while let Some(c) = chars.next() {
        if c != '_' {
            value.push(c);
            continue;
        }
        let c = chars.next().ok_or(Failure::Permission)?;
        if c == '_' {
            value.push('_');
            continue;
        }
        let hi = c.to_digit(16).ok_or(Failure::Permission)?;
        let lo = chars
            .next()
            .and_then(|v| v.to_digit(16))
            .ok_or(Failure::Permission)?;
        let ch = char::from_u32(0x600 + hi * 16 + lo).ok_or(Failure::Permission)?;
        let mut literal = [0; 4];
        for byte in ch.encode_utf8(&mut literal).bytes() {
            value.push_str(&format!("%{byte:02X}"));
        }
    }
    if compact(&value)? != target {
        return Err(Failure::Permission);
    }
    Ok(value)
}

pub fn url(href: &str) -> Option<String> {
    let path = web::path::<Registration>(href)?;
    let key = compact(path).ok()?;
    Some(format!("{}/{}", Registration::BASE, expand(&key).ok()?))
}

pub fn cards(body: &str, selector: &str, fields: &[web::Field], more: bool) -> Result<BookPage> {
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    for row in web::rows(body, selector, fields, 256)? {
        let (Some(href), Some(label)) = (web::field(&row, 0).and_then(url), web::field(&row, 1))
        else {
            continue;
        };
        if blocked(label) || web::field(&row, 4).is_some_and(blocked) {
            continue;
        }
        let cover = web::field(&row, 2).or_else(|| web::field(&row, 3));
        if let Some(book) = web::item::<Registration>(&href, label, cover)
            && seen.insert(book.key.clone())
        {
            page.books.push(book);
        }
    }
    page.has_next_page = more && !page.books.is_empty();
    Ok(page)
}

pub fn film(path: &str, title: &str) -> Result<Vec<Episode>> {
    let target = compact(path)?;
    if !Registration::playable(&target) {
        return Err(Failure::Permission);
    }
    Ok(vec![Episode {
        target,
        title: title.into(),
        number: None,
        season: None,
    }])
}

#[derive(Default)]
pub struct Episodes {
    ordered: BTreeMap<(Option<u32>, u32), Episode>,
    targets: BTreeSet<String>,
}

impl Episodes {
    pub fn add(
        &mut self,
        href: &str,
        title: &str,
        season: Option<u32>,
        episode: u32,
    ) -> Result<()> {
        let Some(path) = web::path::<Registration>(href) else {
            return Ok(());
        };
        let target = compact(path)?;
        if title.len() > 512 || blocked(title) || !Registration::playable(&target) {
            return Ok(());
        }
        let key = (season, episode);
        if let Some(old) = self.ordered.get(&key) {
            if old.target != target {
                return Err(Failure::Stale);
            }
            return Ok(());
        }
        if !self.targets.insert(target.clone()) {
            return Err(Failure::Stale);
        }
        self.ordered.insert(
            key,
            Episode {
                target,
                title: if title.is_empty() {
                    episode.to_string()
                } else {
                    title.to_owned()
                },
                number: Some(episode),
                season: season.map(|n| (n, format!("الموسم {n}"))),
            },
        );
        Ok(())
    }

    pub fn finish(self) -> Vec<Episode> {
        self.ordered.into_values().collect()
    }
}

pub const PUBLIC: &str = concat!(
    ":not([onclick]):not([hidden]):not([data-drm]):not([data-encrypted]):not([data-license])",
    ":not([data-headers]):not([data-key]):not([data-referer]):not([data-cookie])",
    ":not(.preview):not(.trailer):not(.ad)"
);

pub fn files(html: &str, selector: &str, attr: &'static str) -> Result<Vec<Row>> {
    web::rows(
        html,
        &format!("{selector}{PUBLIC}"),
        &[
            ("", attr),
            ("", "label"),
            ("", ""),
            ("", "type"),
            ("", "hreflang"),
            ("", "srclang"),
        ],
        64,
    )
}

pub fn collect(page: &str, rows: &[Row], links: &mut Links) -> Result<bool> {
    let mut video = false;
    for row in rows {
        let Some(raw) = web::field(row, 0) else {
            continue;
        };
        let label = web::field(row, 1)
            .or_else(|| web::field(row, 2))
            .unwrap_or_default();
        if raw.contains(['?', '#', '%', '\\'])
            || raw.starts_with("//")
            || blocked(raw)
            || blocked(label)
            || raw.split('/').any(|s| matches!(s, "." | ".."))
        {
            continue;
        }
        let Some(url) = web::direct_url(page, raw) else {
            continue;
        };
        let mut hash = DefaultHasher::new();
        hash.write(url.as_bytes());
        let id = format!("{:x}", hash.finish());
        let mime = web::field(row, 3);
        if let Some(language) = web::field(row, 4).or_else(|| web::field(row, 5))
            && let Some(mut subtitle) = media::caption(&url, language, mime)
        {
            subtitle.key.push_str(&format!(":{id}"));
            links.add(subtitle)?;
        } else if let Some(stream) = media::video(
            &url,
            mime,
            Registration::NAME,
            media::quality(label),
            None,
            None,
            &id,
        ) {
            video |= links.add(stream)?;
        }
    }
    Ok(video)
}

pub fn more(body: &str, next: u32) -> Result<bool> {
    Ok(!web::rows(
        body,
        &format!("a[rel=next], a.next.page-numbers, a[href$='/page/{next}/']"),
        &[("", "href")],
        16,
    )?
    .is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_episode_slug_round_trips_without_hidden_route_controls() {
        let key = compact("episode/وادي_١/").expect("compact Arabic episode slug");
        assert_eq!(
            expand(&key).expect("expand local episode key"),
            "episode/%D9%88%D8%A7%D8%AF%D9%8A_%D9%A1/"
        );
        assert_eq!(digits("١٢"), Some(12));
        for raw in [
            "login/1",
            "episode/%2F/1",
            "a/%25",
            "a/../b",
            "movie/x?next=1",
        ] {
            assert!(compact(raw).is_err());
        }
        assert!(expand("movie/one_").is_err());
    }
}
