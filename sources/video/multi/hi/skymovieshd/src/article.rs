// SPDX-License-Identifier: Apache-2.0
//! Public article and episode binding shared by SkyMoviesHD and MLSBD.
//! The deferred key contains the article and explicit coordinates only.
//! Refresh the article under the selected server grant before resolving.
use crate::Registration;
use omnira_regional_video::{
    media,
    web::{self, Episode, Result, Row, Web},
};
use omnira_source_sdk::{capabilities::Failure, content::Track, templates::playback::Links};
use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hasher},
};

pub fn exclude(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("18+")
        || lower.contains("18-plus")
        || lower.contains("hot-short-film")
        || lower.contains("hot short film")
        || lower.split(|c: char| !c.is_alphanumeric()).any(|part| {
            matches!(
                part,
                "adult"
                    | "erotic"
                    | "xxx"
                    | "nsfw"
                    | "unrated"
                    | "uncensored"
                    | "trailer"
                    | "teaser"
                    | "sample"
                    | "preview"
                    | "bookmark"
            )
        })
}

fn number(digits: &str) -> Option<u32> {
    if digits.len() > 6 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|n| *n > 0)
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Position {
    season: Option<u32>,
    episode: Option<u32>,
}

impl Position {
    fn merge(self, other: Self) -> Option<Self> {
        fn agree(left: Option<u32>, right: Option<u32>) -> Option<Option<u32>> {
            if left.is_some() && right.is_some() && left != right {
                None
            } else {
                Some(left.or(right))
            }
        }
        Some(Self {
            season: agree(self.season, other.season)?,
            episode: agree(self.episode, other.episode)?,
        })
    }

    fn from_text(text: &str) -> Option<Self> {
        if text.len() > 1024 || exclude(text) {
            return None;
        }
        let lower = text.to_ascii_lowercase();
        let mut words = lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| !s.is_empty())
            .peekable();
        let mut result = Self::default();
        while let Some(word) = words.next() {
            let mut part = Self::default();
            let tagged = |prefix| {
                word.strip_prefix(prefix)
                    .filter(|s| s.starts_with(|c: char| c.is_ascii_digit()))
            };
            match word {
                "combined" | "pack" | "episodes" | "batch" | "zip" | "drm" | "premium"
                | "login" | "password" | "locked" | "subscribe" | "embed" => return None,
                "season" => part.season = Some(number(words.next()?)?),
                "episode" | "ep" => part.episode = Some(number(words.next()?)?),
                _ if tagged("s").is_some() => {
                    let value = tagged("s")?;
                    if let Some((season, episode)) = value.split_once('e') {
                        part.season = Some(number(season)?);
                        part.episode = Some(number(episode)?);
                    } else {
                        part.season = Some(number(value)?);
                    }
                }
                _ => {
                    let Some(s) = tagged("ep").or_else(|| tagged("e")) else {
                        continue;
                    };
                    part.episode = Some(number(s)?);
                }
            }
            if words
                .peek()
                .is_some_and(|v| matches!(*v, "to" | "through" | "and") || number(v).is_some())
            {
                return None;
            }
            result = result.merge(part)?;
        }
        Some(result)
    }

    fn token(self) -> String {
        match (self.season, self.episode) {
            (Some(s), Some(e)) => format!("s{s}e{e}"),
            (None, Some(e)) => format!("e{e}"),
            _ => "film".into(),
        }
    }
}

pub fn kind(path: &str) -> Result<&'static str> {
    let fields = Position::from_text(path).ok_or(Failure::InvalidResponse)?;
    if fields != Position::default()
        || path
            .to_ascii_lowercase()
            .split(|v: char| !v.is_alphanumeric())
            .any(|v| v == "series")
    {
        Ok("series")
    } else {
        Ok("movie")
    }
}

fn selected(target: &str) -> Option<(&str, Position)> {
    let (key, path) = target.split_once('/')?;
    let kind = Registration::kind(path).ok()?;
    let position = Position::from_text(key)?;
    let article = Position::from_text(path)?;
    if position.token() != key
        || (kind == "series") != position.episode.is_some()
        || article.merge(position)? != position
    {
        return None;
    }
    Some((path, position))
}

pub fn playable(target: &str) -> bool {
    selected(target).is_some()
}

fn delivery(label: &str) -> (Option<&'static str>, Option<&'static str>) {
    let lower = label.to_ascii_lowercase();
    if lower.contains("dual audio") {
        return (None, Some("Dual audio"));
    }
    if lower.contains("multi audio") {
        return (None, Some("Multi audio"));
    }
    let dubbed = lower.contains("dubbed");
    if !dubbed && !lower.contains("audio") {
        return (None, None);
    }
    let mut tags = lower
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter_map(|v| match v {
            "english" => Some("en"),
            "bangla" | "bengali" => Some("bn"),
            "hindi" => Some("hi"),
            "tamil" => Some("ta"),
            "telugu" => Some("te"),
            "malayalam" => Some("ml"),
            "kannada" => Some("kn"),
            "marathi" => Some("mr"),
            "punjabi" => Some("pa"),
            "urdu" => Some("ur"),
            _ => None,
        });
    let single = tags.next().filter(|first| tags.all(|v| v == *first));
    (single, dubbed.then_some("Dubbed"))
}

pub fn track(url: &str, label: &str, lang: Option<&str>, mime: Option<&str>) -> Option<Track> {
    let mut id = DefaultHasher::new();
    id.write(url.as_bytes());
    let id = format!("{:x}", id.finish());
    if let Some(lang) = lang
        && let Some(mut cc) = media::caption(url, lang, mime)
    {
        cc.key.push_str(&format!(":{id}"));
        return Some(cc);
    }
    let (audio, edition) = delivery(label);
    let mut track = media::video(
        url,
        mime,
        Registration::NAME,
        media::quality(label),
        None,
        audio,
        &id,
    )?;
    track.edition = edition.map(str::to_owned);
    Some(track)
}

type Parts = BTreeMap<Position, Vec<Track>>;
type Candidate = fn(&str, &str, Option<&str>, Option<&str>) -> Option<Track>;

fn grouped(
    path: &str,
    heading: &str,
    anchors: &[Row],
    sections: bool,
    candidate: Candidate,
) -> Result<Parts> {
    let series = Registration::kind(path)? == "series";
    if Registration::EXTRACTOR_ROUTING && !series && kind(path)? == "series" {
        return Err(Failure::Stale);
    }
    let identity = Position::from_text(path)
        .and_then(|p| p.merge(Position::from_text(heading)?))
        .ok_or(Failure::Stale)?;
    if !series && identity != Position::default() {
        return Err(Failure::Stale);
    }
    let mut current = (!sections).then_some(identity);
    let mut groups: Parts = BTreeMap::new();
    for row in anchors {
        let [href, label, lang, mime, classes] = row.as_slice() else {
            continue;
        };
        let label = label.as_deref().unwrap_or_default().trim();
        let Some(href) = href else {
            if sections {
                current = classes
                    .as_deref()
                    .filter(|v| v.split_whitespace().any(|c| c == "download"))
                    .and_then(|_| identity.merge(Position::from_text(label)?));
            }
            continue;
        };
        let Some(current) = current else { continue };
        if href.contains(['?', '#', '%', '\\'])
            || href.starts_with("//")
            || href.len() > 1024
            || label.to_ascii_lowercase().contains("watch online")
        {
            continue;
        }
        let Some(selection) = Position::from_text(label).and_then(|p| current.merge(p)) else {
            continue;
        };
        if series != selection.episode.is_some() || !series && selection.season.is_some() {
            continue;
        }
        let url = if href.starts_with('/') {
            format!("{}{href}", Registration::BASE)
        } else {
            href.to_owned()
        };
        let Some((_, file)) = url.strip_prefix("https://").and_then(|u| u.split_once('/')) else {
            continue;
        };
        if file.split('/').any(|part| matches!(part, "." | ".." | ""))
            || Position::from_text(file).and_then(|p| selection.merge(p)) != Some(selection)
        {
            continue;
        }
        if let Some(item) = candidate(&url, label, lang.as_deref(), mime.as_deref()) {
            groups.entry(selection).or_default().push(item);
        }
    }
    if Registration::EXTRACTOR_ROUTING {
        // A single external item cannot identify two different episodes.
        // Keep unrelated mirrors and all unambiguous direct renditions.
        let mut owners = BTreeMap::new();
        for (&position, items) in &groups {
            for key in items.iter().filter_map(|t| t.deferred_key.as_ref()) {
                let owner = owners.entry(key.clone()).or_insert(Some(position));
                if *owner != Some(position) {
                    *owner = None;
                }
            }
        }
        for items in groups.values_mut() {
            items.retain(|t| {
                t.deferred_key
                    .as_ref()
                    .is_none_or(|key| owners.get(key).is_some_and(Option::is_some))
            });
        }
    }
    groups.retain(|_, links| links.iter().any(|track| track.kind == "video"));
    Ok(groups)
}

pub fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
    episodes_with(path, html, track)
}

pub fn episodes_with(path: &str, html: &str, candidate: Candidate) -> Result<Vec<Episode>> {
    let (title, anchors) = crate::article_rows(path, html)?;
    let mut items = vec![];
    for position in grouped(path, &title, &anchors, crate::SECTIONS, candidate)?.into_keys() {
        let target = format!("{}/{path}", position.token());
        if target.len() > 190 {
            continue;
        }
        items.push(Episode {
            target,
            title: position
                .episode
                .map_or_else(|| title.clone(), |n| n.to_string()),
            number: position.episode,
            season: position.season.map(|s| (s, s.to_string())),
        });
    }
    Ok(items)
}

pub fn tracks(target: &str, kind: Option<&str>, candidate: Candidate) -> Result<Vec<Track>> {
    let (path, position) = selected(target).ok_or(Failure::Permission)?;
    if let Some(kind) = kind
        && Registration::kind(path)? != kind
    {
        return Err(Failure::Permission);
    }
    let body = web::fetch::<Registration>(&format!("{}/{path}", Registration::BASE))?;
    let (title, anchors) = crate::article_rows(path, &body)?;
    let mut parts = grouped(path, &title, &anchors, crate::SECTIONS, candidate)?;
    parts.remove(&position).ok_or(Failure::Unavailable)
}

pub fn load(target: &str, links: &mut Links) -> Result<()> {
    for file in tracks(target, None, track)? {
        links.add(file)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinate_pairs_never_fall_back_to_row_order_or_a_pack() {
        let one = Position::from_text("S02E03").unwrap();
        let two = Position::from_text("Season 02 Episode 3").unwrap();
        assert_eq!(one, two);
        assert_eq!(one.token(), "s2e3");
        assert!(
            one.merge(Position::from_text("Episode 30").unwrap())
                .is_none()
        );
        for label in [
            "Episode 3-4",
            "Episode 3 to 5",
            "Combined",
            "18+",
            "Unrated",
            "Trailer",
        ] {
            assert!(Position::from_text(label).is_none());
        }
    }

    #[test]
    fn same_quality_mirrors_stay_separate_while_opaque_urls_are_not_media() {
        let video = |url| track(url, "720p Hindi Dubbed", None, None);
        let a = video("https://one.example.org/file.mp4").unwrap();
        let b = video("https://two.example.org/file.mp4").unwrap();
        assert_ne!(a.key, b.key);
        assert_eq!(a.language.as_deref(), Some("hi"));
        assert!(video("https://one.example.org/link/1").is_none());
        assert!(video("http://one.example.org/file.mp4").is_none());
    }
}
