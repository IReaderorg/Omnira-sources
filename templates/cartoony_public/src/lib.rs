// SPDX-License-Identifier: Apache-2.0
//! Reversible public Arabic slugs for the regional video template. Player
//! handles have no query, URL or authority. Catalog URLs remain provider URLs.
use omnira_regional_video::{
    media,
    web::{self, Episode, Result, Web},
};
use omnira_source_sdk::{capabilities::Failure, templates::playback::Links};
use std::hash::{DefaultHasher, Hasher};

const LETTERS: &str = "ءآأؤإئابةتثجحخدذرزسشصضطظعغـفقكلمنهوىي٠١٢٣٤٥٦٧٨٩";
const CODES: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

// Encode only the Arabic characters in provider slugs. A literal underscore
// doubles so an ASCII title cannot alias an Arabic one. No decoded delimiter.
pub fn target(path: &str) -> Option<String> {
    if path.len() > 768 || path.contains('+') { return None; }
    let mut chunks = path.split('%');
    chunks.next()?;
    for encoded in chunks {
        if !encoded.as_bytes().first().is_some_and(|b| matches!(*b, b'8'..=b'9' | b'A'..=b'F' | b'a'..=b'f')) {
            return None;
        }
    }
    let plain = web::form_value(path)?;
    let mut output = String::new();
    for c in plain.chars() {
        match c {
            '_' => output.push_str("__"),
            '/' | '-' | 'a'..='z' | 'A'..='Z' | '0'..='9' => output.push(c),
            _ => {
                let n = LETTERS.chars().position(|x| x == c)?;
                output.push('_');
                output.push(char::from(*CODES.get(n)?));
            }
        }
    }
    web::route(&output).ok()?;
    Some(output)
}

pub fn decode(handle: &str) -> Option<String> {
    web::route(handle).ok()?;
    let mut output = String::new();
    let mut bytes = handle.bytes();
    while let Some(b) = bytes.next() {
        if b != b'_' {
            output.push(char::from(b));
            continue;
        }
        let code = bytes.next()?;
        if code == b'_' {
            output.push('_');
        } else {
            output.push(LETTERS.chars().nth(CODES.iter().position(|c| *c == code)?)?);
        }
    }
    (target(&output)?.as_str() == handle).then_some(output)
}

pub fn catalog_path(raw: &str) -> Result<&str> {
    target(raw).map(|_| raw).ok_or(Failure::InvalidResponse)
}

pub fn episode<T: Web>(href: &str, title: &str, number: Option<u32>) -> Option<Episode> {
    let path = web::path::<T>(href)?;
    let handle = target(path)?;
    let name = title.trim();
    if !T::playable(&handle) || name.is_empty() || name.len() > 512 || name.chars().any(char::is_control) {
        return None;
    }
    Some(Episode {
        target: handle,
        title: name.to_owned(),
        number: number.filter(|n| *n <= 999_999),
        season: None,
    })
}

// A literal HTTPS file on a displayed server. Keep different origins apart
// even when two servers offer the same quality. Never retain a signed query,
// a provider URL or an ordinal as an identity. The host reviews media origins.
pub fn add<T: Web>(links: &mut Links, raw: &str, label: Option<&str>) -> Result<bool> {
    let Some((domain, path)) = raw.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
        return Ok(false);
    };
    if raw.contains(['?', '#', '\\', '%', '@']) || raw.matches("://").count() != 1
        || path.split('/').any(|part| matches!(part.to_ascii_lowercase().as_str(),
            "" | "." | ".." | "embed" | "proxy" | "trailer" | "preview" | "drm" | "ads"))
    {
        return Ok(false);
    }
    let mut site = DefaultHasher::new();
    site.write(domain.as_bytes());
    let quality = label.and_then(media::quality);
    let Some(track) = media::video(raw, None, T::NAME, quality, None, None, &site.finish().to_string()) else {
        return Ok(false);
    };
    links.add(track)
}

pub fn player<T: Web>(page: &str, body: &str, links: &mut Links) -> Result<bool> {
    if web::rows(body, "video", &[("", "id")], 2)?.is_empty() {
        return Ok(false);
    }
    web::html5(page, body, T::NAME, T::PLAYER, links)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_and_literal_escape_are_distinct() {
        for value in ["مسلسل-النهر/الحلقة-١", "movie/_a_b2/", "River"] {
            let decoded = target(value).and_then(|s| decode(&s));
            assert_eq!(decoded.as_deref(), Some(value));
        }
        assert_eq!(target("film/%D9%81"), target("film/ف"));
        assert_ne!(target("film/_a"), target("film/ء"));
        for value in ["episode/%2E", "movie//x", "auth/movie", "https://other.example", "login", "movie/%2Fid", "watch?id=5", "movie/%25xx"] {
            assert!(target(value).is_none());
        }
        assert!(decode("movie/a_").is_none());
    }
}
