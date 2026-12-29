// SPDX-License-Identifier: Apache-2.0
//! A candidate is only a descriptor. The player decides whether it may
//! contact the selected media and caption sites.
use omnira_source_sdk::{content::Track, templates::media::subtitle};
use serde_json::Value;

pub(crate) fn standalone(row: &Value) -> bool {
    let hints = &row["behaviorHints"];
    row.is_object()
        && (hints.is_null() || hints.is_object())
        && [row, hints].iter().all(|obj| {
            [
                "drm",
                "protected",
                "isDrm",
                "requiresAuth",
                "requiresLogin",
                "premium",
                "isPremium",
                "locked",
                "isTrailer",
                "isPreview",
                "isEncrypted",
                "isExternal",
                "notWebReady",
            ]
            .iter()
            .all(|key| obj[*key].is_null() || obj[*key].as_bool() == Some(false))
                && [
                    "headers",
                    "proxyHeaders",
                    "requestHeaders",
                    "license",
                    "licenseUrl",
                    "widevine",
                    "cookies",
                    "cookie",
                    "referer",
                    "referrer",
                    "authorization",
                    "externalUrl",
                    "embed",
                    "iframe",
                    "infoHash",
                    "ytId",
                ]
                .iter()
                .all(|key| obj[*key].is_null())
        })
}

pub(crate) fn expiration(row: &Value) -> Option<Option<u64>> {
    match row.get("expiresAt").or_else(|| row.get("expires_at")) {
        None | Some(Value::Null) => Some(None),
        Some(value) => Some(Some(
            value
                .as_u64()
                .filter(|t| (1..=253_402_300_799).contains(t))?,
        )),
    }
}

pub fn label(raw: &str) -> Option<&str> {
    let label = raw.trim();
    (!label.is_empty()
        && label.len() <= 48
        && label
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ')))
    .then_some(label)
}

pub fn language(raw: &str) -> Option<&str> {
    label(raw).filter(|tag| {
        tag.split(['-', '_']).all(|part| {
            (1..=12).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
        })
    })
}

/// Canonicalize explicit player language fields without treating arbitrary
/// labels (or a rendition description) as language tags.
pub(crate) fn player_language(raw: &str) -> Option<&str> {
    let fixed = match raw.trim().to_lowercase().as_str() {
        "english" | "english cc" => "en",
        "deutsch" | "german" => "de",
        "indonesian" | "indonesia" | "bahasa indonesia" => "id",
        "japanese" | "日本語" => "ja",
        "arabic" | "العربية" => "ar",
        "español" | "spanish" => "es",
        "português" | "portuguese" => "pt",
        "français" | "french" => "fr",
        "italiano" | "italian" => "it",
        "hindi" | "हिंदी" => "hi",
        "korean" => "ko",
        "українська" | "ukrainian" => "uk",
        "русский" | "русская" | "russian" => "ru",
        "polski" | "polish" => "pl",
        "türkçe" | "turkish" => "tr",
        _ => {
            return language(raw).filter(|s| {
                s.split(['-', '_']).next().is_some_and(|part| {
                    (2..=3).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphabetic())
                })
            });
        }
    };
    Some(fixed)
}

pub fn quality(raw: &str) -> Option<u32> {
    raw.split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|word| {
            let word = word.to_ascii_lowercase();
            match word.as_str() {
                "4k" | "2160p" => Some(2160),
                "1440p" => Some(1440),
                "1080p" | "fhd" => Some(1080),
                "720p" => Some(720),
                "576p" => Some(576),
                "480p" => Some(480),
                "360p" => Some(360),
                "240p" => Some(240),
                _ => None,
            }
        })
}

/// Interpret explicit audio labels, never a provider URL or a caption's
/// hreflang. Different named audio languages do not become a guessed default.
pub fn audio_hint(raw: &str) -> (Option<&'static str>, bool) {
    let mut tag = None;
    for word in raw.split(|c: char| !c.is_alphanumeric() && !matches!(c, '\u{0900}'..='\u{097f}')) {
        let next = match word.to_ascii_lowercase().as_str() {
            "dual" | "multi" => return (None, true),
            "hindi" | "हिंदी" | "हिन्दी" => "hi",
            "english" => "en",
            "tamil" => "ta",
            "telugu" => "te",
            "bengali" | "bangla" => "bn",
            "punjabi" => "pa",
            "malayalam" => "ml",
            "kannada" => "kn",
            "japanese" => "ja",
            "korean" => "ko",
            "spanish" => "es",
            _ => continue,
        };
        if tag.is_some_and(|found| found != next) {
            return (None, true);
        }
        tag = Some(next);
    }
    (tag, false)
}

/// Attach only typed hints from the selected control to a known server.
/// Never copy raw anchor text, a filename or a URL into its visible label.
pub fn describe_choice(track: &mut Track, text: &str, multi_label: &'static str) {
    if track.deferred_key.is_none() || track.kind != "video" || text.len() > 512 {
        return;
    }
    let mut heights = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(quality);
    if let Some(first) = heights.next()
        && heights.all(|h| h == first)
        && let Some(server) = track.server.as_deref()
    {
        let value = format!("{server} {first}p");
        if label(&value).is_some() {
            track.label = value;
        }
    }
    let (spoken, multiple) = audio_hint(text);
    if multiple {
        track.language = None;
        track.edition = Some(multi_label.to_owned());
    } else if let Some(tag) = spoken {
        track.language = Some(tag.to_owned());
    }
}

fn extension(raw: &str) -> Option<&str> {
    if raw.len() > 4096
        || raw.contains(['\\', '#'])
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    let (site, rest) = raw.strip_prefix("https://")?.split_once('/')?;
    if site.len() > 253
        || !site.contains('.')
        || site.ends_with(".local")
        || site.ends_with(".localhost")
        || !site
            .rsplit('.')
            .next()?
            .bytes()
            .all(|c| c.is_ascii_lowercase())
        || site.split('.').any(|s| {
            s.is_empty()
                || s.len() > 63
                || s.starts_with('-')
                || s.ends_with('-')
                || !s
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
    {
        return None;
    }
    let file = rest.split('?').next()?.rsplit('/').next()?;
    if file.is_empty() {
        return None;
    }
    Some(file.rsplit_once('.').map_or("", |(_, ext)| ext))
}

fn format(v: &str) -> Option<&'static str> {
    match v.split(';').next()?.trim().to_ascii_lowercase().as_str() {
        "m3u8" | "hls" | "application/vnd.apple.mpegurl" | "application/x-mpegurl" => Some("hls"),
        "mp4" | "video/mp4" => Some("mp4"),
        "webm" | "video/webm" => Some("webm"),
        "dash" | "mpd" | "application/dash+xml" => Some("dash"),
        "vtt" | "text/vtt" => Some("vtt"),
        "srt" | "application/x-subrip" => Some("srt"),
        _ => None,
    }
}

fn direct(raw: &str, declared: Option<&str>) -> Option<&'static str> {
    let ext = extension(raw)?;
    let mime = match declared {
        Some(value) if !value.is_empty() => Some(format(value)?),
        _ => None,
    };
    if ext.is_empty() {
        return mime;
    }
    let actual = format(ext)?;
    (!mime.is_some_and(|m| m != actual)).then_some(actual)
}

pub fn video(
    raw: &str,
    declared: Option<&str>,
    provider: &str,
    quality: Option<u32>,
    dimensions: Option<(u32, u32)>,
    lang: Option<&str>,
    id: &str,
) -> Option<Track> {
    let kind = direct(raw, declared)?;
    if !matches!(kind, "hls" | "mp4" | "webm" | "dash") {
        return None;
    }
    let provider = label(provider)?;
    let lang = lang.and_then(language);
    let id = label(id).unwrap_or_default();
    let name = dimensions
        .map(|(_, h)| h)
        .or(quality)
        .map(|height| format!("{height}p"))
        .unwrap_or_else(|| kind.to_ascii_uppercase());
    // No path, query, playback signature or current row number participates in identity.
    let key = format!(
        "video:{provider}:{kind}:{name}:{}:{id}",
        lang.unwrap_or_default()
    );
    let mut track = Track::file(&key, "video", &name, raw.to_owned());
    track.adaptive = matches!(kind, "hls" | "dash");
    track.format = Some(kind.into());
    track.server = Some(provider.into());
    track.language = lang.map(str::to_owned);
    if let Some((width, height)) =
        dimensions.filter(|(w, h)| (1..=65536).contains(w) && (1..=65536).contains(h))
    {
        track.width = Some(width);
        track.height = Some(height);
    }
    Some(track)
}

pub fn caption(raw: &str, lang: &str, declared: Option<&str>) -> Option<Track> {
    let kind = direct(raw, declared)?;
    let lang = language(lang)?;
    if !matches!(kind, "vtt" | "srt") {
        return None;
    }
    Some(subtitle(
        &format!("subtitle:{lang}:{kind}"),
        lang,
        kind,
        raw.to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_hints_distinguish_public_choices_without_changing_destinations() {
        let make = || {
            crate::routing::by_origin(
                "service-1",
                "File",
                "https://files.example.org",
                "csx1.file.River09",
            )
            .expect("approved reference")
        };
        let mut file = make();
        describe_choice(&mut file, "Download [हिंदी] 1080p", "Multi Audio");
        assert_eq!(file.key, make().key);
        assert_eq!(file.deferred_key, make().deferred_key);
        assert_eq!(file.server.as_deref(), Some("File"));
        assert_eq!(file.label, "File 1080p");
        assert_eq!(file.language.as_deref(), Some("hi"));
        let mut multi = make();
        describe_choice(&mut multi, "Tamil / English 720p & 1080p", "Multi Audio");
        assert_eq!(multi.label, "File");
        assert!(multi.language.is_none());
        assert_eq!(multi.edition.as_deref(), Some("Multi Audio"));
        assert!(!multi.cast && !multi.download);
    }

    #[test]
    fn refuses_pages_credentials_and_inconsistent_mime() {
        for raw in [
            "http://media.example.test/test.mp4",
            "https://media.example.test/player.html",
            "https://user@media.example.test/x.mp4",
            "https://localhost/x.mp4",
            "https://127.0.0.1/x.mp4",
            "https://media.example.test/test.webm",
            "https://media.example.test/bad.mp4#track",
        ] {
            assert!(direct(raw, Some("video/mp4")).is_none());
        }
        let a = video(
            "https://cdn.example.test/a.mp4?v=2",
            None,
            "Server",
            Some(720),
            None,
            None,
            "",
        )
        .expect("video");
        let b = video(
            "https://cdn.example.test/a.mp4?v=3",
            None,
            "Server",
            Some(720),
            None,
            None,
            "",
        )
        .expect("renewal");
        assert_eq!(a.key, b.key);
        assert!(!a.cast && !a.download && a.width.is_none() && a.height.is_none());
        assert_eq!(
            caption("https://cdn.example.test/cc", "en", Some("text/vtt"))
                .expect("typed")
                .format
                .as_deref(),
            Some("vtt")
        );
    }
}
