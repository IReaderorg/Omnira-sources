// SPDX-License-Identifier: GPL-3.0-or-later
//! One selected article, no child requests. HTML landing pages, encrypted
//! wrappers and combined season downloads cannot stand in for an episode.
use super::{BOLLY, MLS, Row, Scope, Site, coordinate, pair, preview};
use crate::renditions;
use omnira_source_sdk::{capabilities::Failure, templates::playback::Links};
use serde_json::json;
use std::hash::{DefaultHasher, Hasher};

// Only fixed, public delivery labels. Never infer an audio language from
// the film's name or a CDN's filename.
fn language(word: &str) -> Option<&'static str> {
    Some(match word {
        "hindi" => "hi",
        "bengali" | "bangla" => "bn",
        "english" => "en",
        "tamil" => "ta",
        "telugu" => "te",
        "kannada" => "kn",
        "malayalam" => "ml",
        "punjabi" => "pa",
        "marathi" => "mr",
        "gujarati" => "gu",
        "urdu" => "ur",
        "korean" => "ko",
        "japanese" => "ja",
        _ => return None,
    })
}

pub(super) fn delivery_word(word: &str) -> bool {
    let word = word.trim_matches(['(', ')', '[', ']', ',', '+']);
    language(word).is_some() || matches!(
        word,
        "4k" | "hd" | "360p" | "480p" | "720p" | "1080p" | "2160p" | "web-dl"
            | "webrip" | "hdrip" | "bluray" | "dvdrip" | "dual" | "multi" | "audio" | "dubbed"
    )
}

pub(super) fn excluded(text: &str) -> bool {
    text.contains("18+") || text.split(|c: char| !c.is_ascii_alphanumeric()).any(|token| {
        matches!(token.to_ascii_lowercase().as_str(), "adult" | "nsfw" | "xxx" | "unrated")
    })
}

fn audio(label: &str) -> (Option<&'static str>, Option<&'static str>) {
    let text = label.to_ascii_lowercase();
    let mut languages = text.split(|c: char| !c.is_ascii_alphabetic()).filter_map(language);
    let first = languages.next();
    if text.contains("dual audio") {
        return (None, Some("Dual audio"));
    }
    if text.contains("multi audio") {
        return (None, Some("Multi audio"));
    }
    let single = first.filter(|&code| languages.all(|other| other == code));
    if text.contains("dubbed") {
        (single, Some("Dubbed"))
    } else if text.contains("audio") {
        (single, None)
    } else {
        (None, None)
    }
}

fn subtitle_language(label: &str) -> Option<&'static str> {
    let text = label.to_ascii_lowercase();
    let words = text.split(|c: char| !c.is_ascii_alphabetic());
    if !words.clone().any(|word| matches!(word, "cc" | "sdh" | "subtitles" | "captions")) {
        return None;
    }
    let mut languages = words.filter_map(language);
    let first = languages.next()?;
    languages.all(|other| other == first).then_some(first)
}

fn numbered(word: &str, prefix: &str) -> bool {
    word.strip_prefix(prefix)
        .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
}

impl Scope {
    pub(super) fn permits(self, label: &str, path: &str) -> bool {
        let expected = match self {
            Self::Season(s, e) | Self::Episode(s, e) => Some((s, e)),
            Self::Film => None,
        };
        let mut selected = !matches!(self, Self::Season(..));
        for value in [label, path] {
            if preview(value) || excluded(value) {
                return false;
            }
            let lower = value.to_ascii_lowercase();
            let mut words = lower
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|v| !v.is_empty())
                .peekable();
            while let Some(word) = words.next() {
                if matches!(
                    word,
                    "sample"
                        | "combined"
                        | "pack"
                        | "batch"
                        | "zip"
                        | "episodes"
                        | "drm"
                        | "locked"
                        | "premium"
                        | "login"
                        | "embed"
                        | "player"
                        | "trailer"
                ) {
                    return false;
                }
                let (season, episode) = match word {
                    "season" => (words.next().and_then(coordinate), None),
                    "episode" | "ep" => (None, words.next().and_then(coordinate)),
                    tag if numbered(tag, "s") && tag.contains('e') => {
                        let Some((s, e)) = pair(tag) else {
                            return false;
                        };
                        (Some(s), Some(e))
                    }
                    tag if numbered(tag, "s") => (coordinate(&tag[1..]), None),
                    tag if numbered(tag, "ep") => (None, coordinate(&tag[2..])),
                    tag if numbered(tag, "e") => (None, coordinate(&tag[1..])),
                    _ => continue,
                };
                let Some((s, e)) = expected else { return false };
                if season.is_none() && episode.is_none()
                    || season.is_some_and(|n| n != s)
                    || episode.is_some_and(|n| n != e)
                    || words
                        .peek()
                        .is_some_and(|v| matches!(*v, "to" | "through") || v.bytes().all(|c| c.is_ascii_digit()))
                {
                    return false;
                }
                selected |= episode.is_some();
            }
        }
        selected
    }
}

fn direct(site: Site, href: &str) -> Option<(String, usize)> {
    if href.len() > 2048 || href.contains(['?', '#', '\\']) || href.starts_with("//") {
        return None;
    }
    let url = if href.starts_with('/') {
        format!("{}{href}", site.origin)
    } else {
        href.to_owned()
    };
    let origin = renditions::candidate(&url)?;
    let path = &url[origin.len() + 1..];
    if path.split('/').any(|part| matches!(part, "" | "." | ".."))
        || path.replace("%20", " ").contains('%')
    {
        return None;
    }
    let start = origin.len();
    Some((url, start))
}

fn bolly_quality(text: &str) -> Option<&str> {
    if text.len() > 256
        || !Scope::Film.permits(text, "")
        || text.to_ascii_lowercase().contains("download")
    {
        return None;
    }
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .find(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "480p" | "720p" | "1080p" | "2160p"
            )
        })
}

pub(super) fn emit(
    site: Site,
    scope: Scope,
    rows: &[Row],
    links: &mut Links,
) -> Result<(), Failure> {
    let mut streams = Vec::new();
    let mut captions = Vec::new();
    let mut heading = None;
    let mut in_section = site != MLS;
    for row in rows {
        let [href, Some(label), language, mime] = row.as_slice() else {
            continue;
        };
        let Some(href) = href else {
            if site == BOLLY {
                heading = bolly_quality(label);
            } else if site == MLS {
                in_section = label.eq_ignore_ascii_case("Download Now");
            }
            continue;
        };
        if !in_section
            || site == BOLLY && scope == Scope::Film && heading.is_none()
            || label.len() > 512
        {
            continue;
        }
        let Some((url, start)) = direct(site, href) else {
            continue;
        };
        let path = &url[start..];
        if !scope.permits(label, &path.replace("%20", " ")) {
            continue;
        }
        let Some((_, extension)) = path.rsplit_once('.') else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();
        let mut id = DefaultHasher::new();
        id.write(url.as_bytes());
        let mut item = json!({"url":url, "id":id.finish(), "type":mime});
        match extension.as_str() {
            "mp4" | "webm" | "m3u8" | "mpd" => {
                if mime.as_deref().is_some_and(|v| {
                    !matches!(
                        v,
                        "video/mp4"
                            | "video/webm"
                            | "application/dash+xml"
                            | "application/vnd.apple.mpegurl"
                            | "application/x-mpegurl"
                    )
                }) {
                    continue;
                }
                // Shared collection projects only a validated quality token
                // from this hint, never an arbitrary row label or file name.
                item["title"] = json!(heading.unwrap_or(label));
                item["description"] = json!(path.rsplit('/').next());
                let (lang, edition) = audio(label);
                item["lang"] = json!(lang);
                item["edition"] = json!(edition);
                item["server"] = json!(site.name);
                streams.push(item);
            }
            "srt" | "vtt" => {
                let Some(lang) = language.as_deref().or_else(|| subtitle_language(label)) else {
                    continue;
                };
                if !(2..=35).contains(&lang.len())
                    || !lang.split('-').all(|part| {
                        (1..=8).contains(&part.len())
                            && part.bytes().all(|b| b.is_ascii_alphanumeric())
                    })
                    || mime.as_deref().is_some_and(|v| {
                        !matches!(v, "text/vtt" | "text/srt" | "application/x-subrip")
                    })
                {
                    continue;
                }
                item["lang"] = json!(lang);
                item["label"] = json!(renditions::caption_label(label));
                captions.push(item);
            }
            _ => {}
        }
    }
    super::super::collect(&streams, &captions, links)
}
