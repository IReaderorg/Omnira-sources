// SPDX-License-Identifier: GPL-3.0-or-later
use super::clean;
use europe_video::{Fail, Result};
use std::collections::{BTreeMap, BTreeSet};
use video_listings::{Episode, MAX_EPISODES};

#[derive(Default)]
pub(super) struct Numbers {
    pub seasons: BTreeSet<u32>,
    episodes: BTreeSet<(Option<u32>, u32)>,
}

// An article can repeat a heading for different resolutions, contain a ZIP
// or give only a season. Never turn a row index or a quality into an episode.
fn coordinate<'a>(word: &'a str, prefixes: &[&str]) -> Option<(u32, &'a str)> {
    let rest = prefixes
        .iter()
        .find_map(|s| word.strip_prefix(s))?
        .trim_start_matches([' ', '.', '-', ':', '_', '#']);
    let n = rest.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=4).contains(&n) {
        return None;
    }
    Some((rest[..n].parse().ok()?, &rest[n..]))
}

impl Numbers {
    pub fn observe(&mut self, heading: &str) -> Result<()> {
        if heading.len() > 1024 {
            return Ok(());
        }
        let text = heading.to_ascii_lowercase();
        if text.contains("zip") {
            return Ok(());
        }
        let mut season = None;
        let mut episode = None;
        let mut ambiguous = false;
        let bytes = text.as_bytes();
        for (i, &b) in bytes.iter().enumerate() {
            if !matches!(b, b's' | b'e') || (i > 0 && bytes[i - 1].is_ascii_alphanumeric()) {
                continue;
            }
            let mut word = &text[i..];
            if let Some((number, rest)) = coordinate(word, &["season", "s"]) {
                if rest.starts_with(|c: char| c.is_ascii_alphabetic()) && !rest.starts_with('e') {
                    continue;
                }
                if season.replace(number).is_some_and(|other| other != number) {
                    ambiguous = true;
                }
                self.seasons.insert(number);
                word = rest;
            }
            if let Some((number, rest)) = coordinate(word, &["episode", "ep", "e"]) {
                if rest.starts_with(|c: char| c.is_ascii_alphanumeric()) {
                    continue;
                }
                let tail = rest.trim_start();
                if ["-", "–", "to ", "&", ","]
                    .into_iter()
                    .filter_map(|s| tail.strip_prefix(s))
                    .any(|v| v.trim_start().starts_with(|c: char| c.is_ascii_digit()))
                {
                    ambiguous = true;
                }
                if episode.replace(number).is_some_and(|other| other != number) {
                    ambiguous = true;
                }
            }
        }
        if !ambiguous && let Some(number) = episode {
            self.episodes.insert((season, number));
        }
        if self.seasons.len() > 128 || self.episodes.len() > MAX_EPISODES {
            return Err(Fail::InvalidResponse);
        }
        Ok(())
    }

    pub fn is_serial(&self) -> bool {
        !self.seasons.is_empty() || !self.episodes.is_empty()
    }

    pub fn entries(self, meta: Option<&[Video]>) -> Result<Vec<Episode>> {
        let mut rows = BTreeMap::new();
        for (season, number) in &self.episodes {
            let season = match (season, self.seasons.len()) {
                (None, 1) => self.seasons.first().copied(),
                (None, 2..) => continue,
                (&season, _) => season,
            };
            rows.insert((season, *number), None);
        }
        // Cinemeta can name a published coordinate or enumerate a season
        // actually listed on the article. Never attach another season.
        if let Some(videos) = meta {
            if videos.len() > 2048 {
                return Err(Fail::InvalidResponse);
            }
            let specified: BTreeSet<_> = self.episodes.iter().map(|(s, _)| *s).collect();
            for video in videos {
                let key = (Some(video.season), video.episode);
                if !rows.contains_key(&key)
                    && (!self.seasons.contains(&video.season)
                        || specified.contains(&key.0)
                        || specified.contains(&None))
                {
                    continue;
                }
                let name = video
                    .name
                    .as_deref()
                    .or(video.title.as_deref())
                    .and_then(|s| clean(s, 512));
                if let Some(existing) = rows.get(&key).and_then(Option::as_ref)
                    && name.as_ref().is_some_and(|s| s != existing)
                {
                    return Err(Fail::InvalidResponse);
                }
                if name.is_some() || !rows.contains_key(&key) {
                    rows.insert(key, name);
                }
                if rows.len() > MAX_EPISODES {
                    return Err(Fail::InvalidResponse);
                }
            }
        }
        Ok(rows
            .into_iter()
            .map(|((season, number), name)| {
                let id = match season {
                    Some(s) => format!("S{s:02}E{number:02}"),
                    None => format!("E{number:02}"),
                };
                Episode {
                    name: name.unwrap_or_else(|| id.clone()),
                    id,
                    season,
                    number: Some(number),
                }
            })
            .collect())
    }
}

#[derive(serde::Deserialize)]
pub(super) struct Video {
    season: u32,
    episode: u32,
    name: Option<String>,
    title: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_seasons_keep_their_numbers_and_qualities_do_not_create_rows() {
        let mut index = Numbers::default();
        for row in [
            "1920p",
            "S02E01",
            "Season 01 Episode 03",
            "S01E03 1080p",
            "Season 1 Ep.02",
            "Episode 7 (Zip)",
            "Ep 5-7",
            "EP 8",
            "Series 2025",
        ] {
            index.observe(row).unwrap();
        }
        let rows = index.entries(None).unwrap();
        assert_eq!(
            rows.iter().map(|e| &*e.id).collect::<Vec<_>>(),
            ["S01E02", "S01E03", "S02E01"]
        );
    }

    #[test]
    fn exact_article_coordinate_or_a_named_season_is_required_for_metadata() {
        let mut index = Numbers::default();
        index.observe("Season 2 1080p").unwrap();
        index.observe("S01E03").unwrap();
        let meta = [(2, 1), (1, 3), (1, 4), (3, 8)].map(|(season, episode)| Video {
            season,
            episode,
            name: Some(format!("Item {episode}")),
            title: None,
        });
        let rows = index.entries(Some(&meta)).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "Item 3");
        assert_eq!(rows[1].id, "S02E01");
    }

    #[test]
    fn season_alone_is_not_an_episode() {
        let mut index = Numbers::default();
        index.observe("Season 10 720p").unwrap();
        assert!(index.is_serial());
        assert!(index.entries(None).unwrap().is_empty());
    }
}
