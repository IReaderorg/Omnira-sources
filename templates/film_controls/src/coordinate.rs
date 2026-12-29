// SPDX-License-Identifier: GPL-3.0-or-later
//! Bind article, heading and control numbers. An unnumbered pack or an
//! ambiguous range is never presented as the first episode.
use omnira_regional_video::web;
use omnira_source_sdk::capabilities::Failure;

pub fn excluded(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "18+",
        "18-plus",
        "18 plus",
        "hot-web-series",
        "hot web series",
        "hot-short-film",
        "hot short film",
        "sign in",
        "log in",
        "members only",
    ]
    .iter()
    .any(|s| lower.contains(s))
        || lower.split(|c: char| !c.is_alphanumeric()).any(|w| {
            matches!(
                w,
                "adult"
                    | "erotic"
                    | "xxx"
                    | "nsfw"
                    | "explicit"
                    | "unrated"
                    | "uncensored"
                    | "screenshot"
                    | "screenshots"
                    | "porn"
                    | "pornographic"
                    | "teaser"
                    | "preview"
                    | "trailer"
                    | "sample"
                    | "premium"
                    | "subscribe"
                    | "protected"
                    | "locked"
                    | "private"
                    | "unlock"
                    | "login"
                    | "signup"
                    | "password"
                    | "drm"
                    | "encrypted"
                    | "captcha"
            )
        })
}

fn number(raw: &str) -> Option<u32> {
    if raw.len() > 6 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok().filter(|n| *n > 0)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd)]
pub struct Slot {
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

impl Slot {
    pub fn constrain(self, other: Self) -> Option<Self> {
        let agrees = |a: Option<u32>, b: Option<u32>| a.is_none() || b.is_none() || a == b;
        if !agrees(self.season, other.season) || !agrees(self.episode, other.episode) {
            return None;
        }
        Some(Self {
            season: self.season.or(other.season),
            episode: self.episode.or(other.episode),
        })
    }

    pub fn parse(text: &str) -> Option<Self> {
        if text.len() > 1024 || excluded(text) {
            return None;
        }
        let lower = text.to_ascii_lowercase();
        let mut words = lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| !s.is_empty())
            .peekable();
        let mut slot = Self::default();
        while let Some(word) = words.next() {
            if matches!(
                word,
                "episodes"
                    | "seasons"
                    | "combined"
                    | "batch"
                    | "pack"
                    | "zip"
                    | "rar"
                    | "archive"
                    | "bundle"
                    | "collection"
                    | "torrent"
            ) {
                return None;
            }
            let mut parsed = Self::default();
            let marked = |prefix| {
                word.strip_prefix(prefix)
                    .filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))
            };
            if let Some(tail) = marked("season").or_else(|| marked("s")) {
                if let Some((n, e)) = tail.split_once('e') {
                    parsed.season = Some(number(n)?);
                    let e = e
                        .strip_prefix("pisode")
                        .or_else(|| e.strip_prefix('p'))
                        .unwrap_or(e);
                    parsed.episode = Some(number(if e.is_empty() { words.next()? } else { e })?);
                } else {
                    parsed.season = Some(number(tail)?);
                }
            } else if let Some(n) = marked("episode")
                .or_else(|| marked("epi"))
                .or_else(|| marked("ep"))
                .or_else(|| marked("e"))
            {
                parsed.episode = Some(number(n)?);
            } else if word == "season"
                || word == "s" && words.peek().and_then(|v| number(v)).is_some()
            {
                parsed.season = Some(number(words.next()?)?);
            } else if matches!(word, "episode" | "epi" | "ep")
                || word == "e" && words.peek().and_then(|v| number(v)).is_some()
            {
                parsed.episode = Some(number(words.next()?)?);
            } else {
                continue;
            }
            if words.peek().is_some_and(|next| {
                matches!(*next, "to" | "through" | "and" | "upto")
                    || next.bytes().all(|c| c.is_ascii_digit())
            }) {
                return None;
            }
            slot = slot.constrain(parsed)?;
        }
        Some(slot)
    }

    pub fn key(self) -> Option<String> {
        match (self.season, self.episode) {
            (Some(s), Some(e)) => Some(format!("s{s}e{e}")),
            (None, Some(e)) => Some(format!("e{e}")),
            (None, None) => Some("film".to_owned()),
            _ => None,
        }
    }

    pub fn matches(self, kind: &str) -> bool {
        match kind {
            "movie" => self == Self::default(),
            "series" => self.episode.is_some(),
            _ => false,
        }
    }
}

pub fn kind(path: &str) -> web::Result<&'static str> {
    let path = web::route(path)?;
    let slug = path.strip_suffix('/').unwrap_or(path);
    let (root, slug) = slug.split_once('/').unwrap_or(("", slug));
    if !matches!(root, "" | "movies" | "tvshows") {
        return Err(Failure::Permission);
    }
    if slug.len() > 160
        || slug.contains('/')
        || !slug.bytes().any(|b| b.is_ascii_alphabetic())
        || matches!(
            slug,
            "page"
                | "category"
                | "view"
                | "contact"
                | "search"
                | "privacy-policy"
                | "about"
                | "register"
                | "dmca"
                | "feed"
                | "join"
                | "settings"
                | "wp-json"
        )
    {
        return Err(Failure::Permission);
    }
    let slot = Slot::parse(slug).ok_or(Failure::Permission)?;
    Ok(
        if root == "tvshows" || slot != Slot::default() || serial(slug) {
            "series"
        } else {
            "movie"
        },
    )
}

pub fn serial(label: &str) -> bool {
    let low = label.to_ascii_lowercase();
    low.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|v| matches!(v, "series" | "webseries"))
        || ["tv show", "tv-show", "tvshow"]
            .iter()
            .any(|word| low.contains(word))
}

pub fn target(raw: &str) -> Option<(&str, Slot)> {
    let (marker, path) = raw.split_once('/')?;
    let slot = Slot::parse(marker)?;
    if slot.key()? != marker
        || !slot.matches(kind(path).ok()?)
        || Slot::parse(path)?.constrain(slot)? != slot
    {
        return None;
    }
    Some((path, slot))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_need_a_single_unambiguous_coordinate() {
        let exact = Slot {
            season: Some(2),
            episode: Some(3),
        };
        for name in [
            "S02Ep(03)",
            "Season 02 Episode-3",
            "S2E3",
            "S2 Ep: 3 720p Hindi",
        ] {
            assert_eq!(Slot::parse(name), Some(exact));
        }
        for name in [
            "s01e03-04",
            "EP 4 to 6",
            "Episode 1 Ep2",
            "S01 S02",
            "S0E1",
            "S2 EP3 Pack",
            "ep04.zip",
            "Episode 0",
            "episode 1 locked",
            "Batch",
        ] {
            assert_eq!(Slot::parse(name), None);
        }
        assert_eq!(target("s2e3/river-s02/"), Some(("river-s02/", exact)));
        for wrong in [
            "s1e3/river-s02/",
            "s2e03/river-s02/",
            "film/river-s02/",
            "e3/river-s02/",
            "s1e2/film/",
            "film/view/file/",
            "film/river?sid=1",
        ] {
            assert_eq!(target(wrong), None);
        }
    }
}
