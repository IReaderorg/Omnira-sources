// SPDX-License-Identifier: Apache-2.0
//! Static player arrays published by the site. Never run scripts, turn
//! availability flags into URLs or follow a player identifier.
use super::{AnimeSama, Failure, Result, Web, media, routes, routing, web};
use omnira_source_sdk::{content::Track, templates::media::Edition};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Table {
    readers: BTreeMap<u8, Vec<Option<String>>>,
    routing: bool,
    choices: bool,
    numbers: Option<Vec<u32>>,
    calls: Vec<(String, String)>,
}

pub(super) fn code(html: &str) -> impl Iterator<Item = &str> {
    // Do not expose markup hidden in comments or inactive HTML templates.
    html.split("<!--")
        .enumerate()
        .filter_map(|(n, block)| {
            if n == 0 {
                Some(block)
            } else {
                block.split_once("-->").map(|(_, rest)| rest)
            }
        })
        .flat_map(|block| block.split("<script").skip(1))
        .filter_map(|script| {
            let (head, text) = script.split_once('>')?;
            if head.contains("src=") || head.contains("application/json") {
                return None;
            }
            text.split_once("</script").map(|(raw, _)| raw)
        })
}

pub(super) fn statements(block: &str) -> impl Iterator<Item = &str> {
    block
        .split("/*")
        .enumerate()
        .filter_map(|(n, chunk)| {
            if n == 0 {
                Some(chunk)
            } else {
                chunk.split_once("*/").map(|(_, rest)| rest)
            }
        })
        .flat_map(|chunk| chunk.split(';'))
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with("//") && !s.starts_with("function"))
}

fn literal(value: &str) -> Option<&str> {
    let first = value.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let inner = value.strip_prefix(first)?.strip_suffix(first)?;
    if inner.contains(first) {
        return None;
    }
    Some(inner)
}

fn unsigned(value: &str) -> Option<u32> {
    let value = value.trim();
    literal(value)
        .unwrap_or(value)
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=5000).contains(n))
}

fn rendition(url: &str, rank: u8, language: &str) -> Option<omnira_source_sdk::content::Track> {
    if url.contains(['?', '#', '@', '%', '\\', '|'])
        || url.matches("://").count() != 1
        || url.split('/').any(|s| {
            matches!(
                s,
                "." | ".." | "embed" | "proxy" | "trailer" | "preview" | "drm"
            )
        })
    {
        return None;
    }
    let audio = match language {
        "vf" | "vf1" | "vf2" => Some("fr"),
        _ => None, // VOSTFR describes subtitles, not the spoken language.
    };
    let server = format!("Lecteur {rank}");
    let quality = url.rsplit('/').next().and_then(media::quality);
    let mut track = media::video(url, None, &server, quality, None, audio, language)?;
    track
        .label
        .push_str(&format!(" · {}", language.to_ascii_uppercase()));
    Some(track)
}

impl Table {
    fn read(&mut self, script: &str) -> Result<()> {
        for statement in statements(script) {
            let Some((left, array)) = statement.split_once('=') else {
                if let Some((name, args)) =
                    statement.strip_suffix(')').and_then(|v| v.split_once('('))
                    && matches!(
                        name.trim(),
                        "resetListe" | "creerListe" | "finirListe" | "newSP" | "newSPF"
                    )
                {
                    if args.len() > 512 || self.calls.len() >= 512 {
                        return Err(Failure::InvalidResponse);
                    }
                    self.calls
                        .push((name.trim().to_string(), args.trim().to_string()));
                }
                continue;
            };
            let left = left.trim();
            let name = ["var ", "let ", "const ", "window.", "globalThis."]
                .iter()
                .find_map(|&prefix| left.strip_prefix(prefix))
                .unwrap_or(left)
                .trim();
            let rank = name
                .strip_prefix("eps")
                .and_then(|r| r.parse::<u8>().ok())
                .filter(|n| (1..=16).contains(n));
            if rank.is_none() && name != "__EPISODE_NUMBERS" {
                continue;
            }
            let Some(values) = array
                .trim()
                .strip_prefix('[')
                .and_then(|a| a.strip_suffix(']'))
            else {
                continue;
            };
            let values = values.trim_end();
            let values = values.strip_suffix(',').unwrap_or(values);
            if values.is_empty() {
                continue;
            }
            let slots = values
                .split(',')
                .map(str::trim)
                .take(513)
                .collect::<Vec<_>>();
            if slots.len() > 512 {
                return Err(Failure::InvalidResponse);
            }
            if let Some(rank) = rank {
                let entries = self.readers.entry(rank).or_default();
                if entries.len() < slots.len() {
                    entries.resize(slots.len(), None);
                }
                for (entry, slot) in entries.iter_mut().zip(slots) {
                    let url = match literal(slot) {
                        Some(url) => url.trim(),
                        None if slot.is_empty()
                            || matches!(
                                slot,
                                "0" | "1" | "null" | "false" | "true" | "undefined"
                            ) =>
                        {
                            ""
                        }
                        // Never shift subsequent entries after expressions or
                        // commas embedded in a quoted field.
                        None => return Err(Failure::InvalidResponse),
                    };
                    if url.is_empty() {
                        continue;
                    }
                    let url = url.replace("\\/", "/");
                    // A registered player with a file-like suffix is still
                    // a player. Never reinterpret it as a direct video.
                    let offered = if super::player_origin::published(&url) {
                        // Existing dedicated Sendvid and Ansembed origins
                        // have their own offers, independent of the registry.
                        true
                    } else if routes::public_player_origin(&url) {
                        self.routing && routes::public_player_for(&url, Edition::anime()).is_some()
                    } else {
                        rendition(&url, rank, "vo").is_some()
                    };
                    if let Some(old) = entry {
                        if offered && url != *old {
                            return Err(Failure::Stale);
                        }
                    } else if offered {
                        *entry = Some(url);
                    }
                }
            } else {
                let numbers = slots
                    .into_iter()
                    .map(unsigned)
                    .collect::<Option<Vec<_>>>()
                    .ok_or(Failure::InvalidResponse)?;
                if self.numbers.as_ref().is_some_and(|n| n != &numbers) {
                    return Err(Failure::Stale);
                }
                self.numbers = Some(numbers);
            }
        }
        Ok(())
    }

    fn numbering(&self, count: usize) -> Result<Vec<u32>> {
        if let Some(nums) = &self.numbers {
            return (nums.len() == count)
                .then(|| nums.clone())
                .ok_or(Failure::InvalidResponse);
        }
        let mut out = Vec::new();
        for (name, raw) in &self.calls {
            match name.as_str() {
                "resetListe" => out.clear(),
                "creerListe" | "finirListe" => {
                    let mut fields = raw.split(',');
                    let from = fields
                        .next()
                        .and_then(unsigned)
                        .ok_or(Failure::InvalidResponse)?;
                    let end = if name == "creerListe" {
                        fields
                            .next()
                            .and_then(unsigned)
                            .ok_or(Failure::InvalidResponse)?
                    } else {
                        from + (count.saturating_sub(out.len()) as u32) - 1
                    };
                    if end < from
                        || end > 5000
                        || end - from >= 512
                        || out.len() + (end - from + 1) as usize > count
                    {
                        return Err(Failure::InvalidResponse);
                    }
                    out.extend(from..=end);
                }
                "newSP" | "newSPF" => return Err(Failure::Unsupported),
                _ => {}
            }
        }
        if out.is_empty() {
            out.extend(1..=count as u32);
        }
        (out.len() == count)
            .then_some(out)
            .ok_or(Failure::InvalidResponse)
    }

    pub(super) fn episodes(&self) -> Result<Vec<(usize, u32)>> {
        let count = self
            .readers
            .values()
            .map(Vec::len)
            .max()
            .unwrap_or_default();
        if count == 0 {
            return Err(Failure::Unavailable);
        }
        let numbers = self.numbering(count)?;
        Ok(numbers
            .into_iter()
            .enumerate()
            .filter(|(pos, _)| self.slots(*pos).next().is_some())
            .collect())
    }

    pub(super) fn slots(&self, index: usize) -> impl Iterator<Item = (u8, &str)> {
        let candidates = self.readers.iter().filter_map(move |(&rank, entries)| {
            entries.get(index)?.as_deref().map(|url| (rank, url))
        });
        // Legacy routing can expose one service only. Do not select one
        // of several mirrors on the user's behalf. Keep direct options
        // and the separately approved Sendvid/Ansembed entries.
        let registered =
            |url: &str| routes::public_player_origin(url) && !super::player_origin::published(url);
        let mut first = None;
        let hide_mirrors = self.routing
            && !self.choices
            && candidates
                .clone()
                .any(|(_, url)| registered(url) && *first.get_or_insert(url) != url);
        candidates.filter(move |(_, url)| !hide_mirrors || !registered(url))
    }

    pub(super) fn deliver(&self, index: usize, number: u32, lang: &str) -> Result<Vec<Track>> {
        let count = self
            .readers
            .values()
            .map(Vec::len)
            .max()
            .unwrap_or_default();
        if count == 0 || self.numbering(count)?.get(index) != Some(&number) {
            return Err(Failure::Stale);
        }
        let mut tracks = Vec::new();
        let mut fresh = BTreeSet::new();
        for (rank, url) in self.slots(index) {
            if super::player_origin::published(url) || !fresh.insert(url) {
                continue;
            }
            if routes::public_player_origin(url) {
                let Some(mut track) = routes::public_player_for(url, Edition::anime()) else {
                    continue;
                };
                let edition = lang.to_ascii_uppercase();
                track
                    .label
                    .push_str(&format!(" - Lecteur {rank} - {edition}"));
                // Routed labels have a stricter alphabet and length than direct video labels.
                if media::label(&track.label).is_none() {
                    track.label = format!("Lecteur {rank} - {edition}");
                }
                track.edition = Some(edition);
                if matches!(lang, "vf" | "vf1" | "vf2") {
                    track.language = Some("fr".to_owned());
                }
                tracks.push(track);
            } else if let Some(track) = rendition(url, rank, lang) {
                tracks.push(track);
            }
        }
        if tracks.is_empty() {
            return Err(Failure::Stale);
        }
        Ok(tracks)
    }
}

// One public document and at most one explicit, same-edition data script.
// Never scan guessed file names or evaluate downloaded programs.
pub(super) fn table(html: &str) -> Result<Table> {
    let routing = routing::ROUTING.supported();
    let mut table = Table {
        routing,
        choices: routing && routing::CHOICES.supported(),
        ..Table::default()
    };
    for block in code(html) {
        table.read(block)?;
    }
    Ok(table)
}

pub(super) fn document(path: &str, remaining: &mut u32) -> Result<String> {
    if *remaining == 0 {
        return Err(Failure::Unavailable);
    }
    *remaining -= 1;
    let url = format!("{}/{path}", AnimeSama::BASE);
    let mut html = web::fetch::<AnimeSama>(&url)?;
    super::verify(path, &html)?;
    let mut scripts = BTreeSet::new();
    for row in web::rows(&html, "script[src]", &[("", "src")], 64)? {
        let Some(src) =
            web::field(&row, 0).filter(|s| s.len() <= 256 && !s.contains(['#', '?', '\\', '%']))
        else {
            continue;
        };
        let Some(full) = web::direct_url(&format!("{url}/"), src) else {
            continue;
        };
        let Some(file) = full
            .strip_prefix(&format!("{url}/"))
            .and_then(|raw| raw.strip_suffix(".js"))
        else {
            continue;
        };
        if !file.is_empty()
            && !file.contains("..")
            && file
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            scripts.insert(full);
        }
    }
    let companion = if scripts.len() == 1 {
        scripts.first()
    } else {
        scripts.iter().find(|s| s.ends_with("/episodes.js"))
    };
    if let Some(script) = companion {
        if *remaining == 0 {
            return Err(Failure::Unavailable);
        }
        *remaining -= 1;
        let data = web::fetch::<AnimeSama>(script)?;
        if data.contains('<') || html.len() + data.len() > 2 * 1024 * 1024 {
            return Err(Failure::InvalidResponse);
        }
        html.push_str("<script>");
        html.push_str(&data);
        html.push_str("</script>");
    }
    Ok(html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_slots_retain_the_original_number_and_reader_rank() {
        let mut t = Table::default();
        t.read("const __EPISODE_NUMBERS = [11,12,13,14]; var eps1=['',1,'lien:1','https://media.example.org/end.mp4'];").expect("array");
        t.read("window.eps2=['https://media.example.org/start.m3u8','','',''];")
            .expect("rank");
        assert_eq!(t.episodes().expect("indices"), vec![(0, 11), (3, 14)]);
        assert!(matches!(t.deliver(3, 13, "vf"), Err(Failure::Stale)));
        let tracks = t.deliver(3, 14, "vf").expect("same original slot");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].server.as_deref(), Some("Lecteur 1"));
        assert_eq!(tracks[0].language.as_deref(), Some("fr"));
    }

    #[test]
    fn the_same_selected_slot_has_reviewed_mirrors_without_a_language_guess() {
        let source =
            "eps1=['https://vidoza.net/River092'];eps2=['https://videzz.net/embed-River009.html'];";
        let mut legacy = Table {
            routing: true,
            ..Table::default()
        };
        legacy.read(source).unwrap();
        assert!(legacy.episodes().unwrap().is_empty());
        let mut on = Table {
            routing: true,
            choices: true,
            ..Table::default()
        };
        on.read(source).unwrap();
        let choices = on.deliver(0, 1, "vostfr").unwrap();
        assert_eq!(choices.len(), 2);
        assert!(choices.iter().all(|track| track.language.is_none()
            && track.url.is_none()
            && track.edition.as_deref() == Some("VOSTFR")
            && !track.cast
            && !track.download));
        assert_ne!(choices[0].key, choices[1].key);
        assert_eq!(
            choices[0].deferred_key.as_deref(),
            Some("extract/org.omnira.en.vidozapublic/relay1.p.River092")
        );
    }

    #[test]
    fn dedicated_sendvid_survives_registry_overlap_without_implicit_episode_choice() {
        let mut old = Table::default();
        old.read("eps1=['https://sendvid.com/embed/River07'];")
            .unwrap();
        assert_eq!(old.episodes().unwrap(), vec![(0, 1)]);
        let mut one = Table {
            routing: true,
            ..Table::default()
        };
        one.read("eps1=['https://sendvid.com/embed/River07'];eps2=['https://csst.online/embed/River07'];").unwrap();
        assert_eq!(one.slots(0).count(), 2);
        let tracks = one.deliver(0, 1, "vf").unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(
            tracks[0].deferred_key.as_deref(),
            Some("extract/org.omnira.uk.csst/csst.River07")
        );
        one.read("eps3=['https://vidoza.net/embed-Mirror02.html'];")
            .unwrap();
        assert_eq!(
            one.slots(0).collect::<Vec<_>>(),
            vec![(1, "https://sendvid.com/embed/River07")]
        );
    }

    #[test]
    fn ambiguous_calls_and_embeds_are_not_replacements() {
        let mut t = Table::default();
        t.read("creerListe(5,6);eps1=['https://embed.example.org/iframe','https://media.example.org/r.mp4'];").expect("range");
        assert_eq!(t.episodes().expect("rows"), vec![(1, 6)]);
        assert!(
            t.read("eps1=['','https://media.example.org/wrong.mp4'];")
                .is_err()
        );
        assert!(rendition("https://media.example.org/r.mp4?signature=private", 1, "vf").is_none());
    }
}
