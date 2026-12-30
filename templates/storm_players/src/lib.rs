// SPDX-License-Identifier: GPL-3.0-or-later
//! A selected episode costs one season lookup and one same-site page.
//! An external embed is a separate dependency, never a call by the catalog.
use europe_video::{Fail, Result, get, text};
use omnira_regional_video::{Site, routing, web};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track},
    templates::media::{self, Edition},
};
use std::collections::{BTreeMap, BTreeSet};

pub struct Episode {
    pub season: u32,
    pub number: u32,
    pub title: String,
    pub page: String,
}

pub fn local<'a>(base: &str, raw: &'a str) -> Option<&'a str> {
    let path = raw
        .strip_prefix(base)
        .and_then(|v| v.strip_prefix('/'))
        .or_else(|| raw.strip_prefix('/'))
        .or_else(|| (!raw.contains(':')).then_some(raw))?;
    web::route(path).ok()
}

// The same links can occur twice in desktop and mobile lists. Keep the
// first public link for an exact duplicate. A slot pointing at different
// pages (or one page assigned to two slots) cannot be chosen safely.
fn coordinates(rows: Vec<Episode>) -> Result<Vec<Episode>> {
    if rows.is_empty() {
        return Err(Fail::Unavailable);
    }
    if rows.len() > 1024 {
        return Err(Fail::InvalidResponse);
    }
    let mut slots = BTreeMap::<_, Episode>::new();
    let mut pages = BTreeMap::new();
    let mut conflicts = BTreeSet::new();
    for row in rows {
        if !(1..=999_999).contains(&row.number)
            || !(1..=999_999).contains(&row.season)
            || text(&row.title, 256).is_none()
        {
            return Err(Fail::InvalidResponse);
        }
        let slot = (row.season, row.number);
        let location = row.page.trim_end_matches('/');
        if let Some(previous) = pages.insert(location.to_owned(), slot)
            && previous != slot
        {
            conflicts.extend([previous, slot]);
        }
        if let Some(other) = slots.get(&slot) {
            if other.page.trim_end_matches('/') != location {
                conflicts.insert(slot);
            }
        } else {
            slots.insert(slot, row);
        }
    }
    slots.retain(|slot, _| !conflicts.contains(slot));
    if slots.is_empty() {
        return Err(Fail::Stale);
    }
    Ok(slots.into_values().collect())
}

// An unmarked child does not make a disabled section public.
pub fn available(selector: &str) -> String {
    let locked = ":is(.locked,.disabled,.premium,.trailer,[data-locked],[data-premium],[aria-disabled=true],[hidden],[data-drm],[data-license])";
    format!("{selector}:not({locked}):not({locked} *)")
}

fn root(raw: &str) -> Result<String> {
    let path = web::route(raw)?;
    let (kind, path) = if let Some(stem) = path.strip_suffix('/') {
        ("d", stem)
    } else if let Some(stem) = path.strip_suffix(".html") {
        ("h", stem)
    } else {
        ("p", path)
    };
    if path.len() > 156 {
        return Err(Fail::InvalidResponse);
    }
    Ok(format!("{kind}.{}", path.replace('/', ".")))
}

fn path(key: &str) -> Result<String> {
    let (prefix, stem) = key.split_once('.').ok_or(Fail::Permission)?;
    let suffix = match prefix {
        "d" => "/",
        "h" => ".html",
        "p" => "",
        _ => return Err(Fail::Permission),
    };
    let path = format!("{}{suffix}", stem.replace('.', "/"));
    if root(&path).as_deref() != Ok(key) {
        return Err(Fail::Permission);
    }
    Ok(path)
}

fn service<S: Site>() -> Result<&'static str> {
    S::ID
        .rsplit('.')
        .next()
        .filter(|s| !s.is_empty())
        .ok_or(Fail::InvalidResponse)
}

fn server<S: Site>(slot: &str, path: &str) -> Result<Track> {
    let key = service::<S>()?;
    let mut track = Track::playback_server(
        key,
        "video",
        S::NAME,
        &format!("builtin.{key}.{slot}.{}", root(path)?),
    )?;
    track.seekable = true;
    Ok(track)
}

pub fn index<S: Site>(req: &Request, episodes: fn(&str) -> Result<Vec<Episode>>) -> Result<Page> {
    let key = &req.work_key;
    let kind = S::kind(key)?;
    let edition = if kind == "movie" {
        Edition::movie()
    } else {
        Edition::series()
    };
    let mut page: Page = edition.work(key, S::NAME, Vec::new()).into();
    page.work.metadata.insert(
        format!("omnira.playback.provider.{}", service::<S>()?),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), S::BASE.to_string())]),
        },
    );
    if kind == "movie" {
        if req.cursor.is_some() {
            return Err(Fail::Stale);
        }
        let segment = edition.segment("main", vec![server::<S>("m", key)?]);
        page.work
            .parts
            .push(edition.part("movie", S::NAME, vec![segment]));
        return Ok(page);
    }
    let mut cursor = req.cursor.as_deref();
    let mut seasons = BTreeSet::new();
    for row in coordinates(episodes(key)?)? {
        let slot = format!("s{}e{}", row.season, row.number);
        if let Some(after) = cursor {
            if after == slot {
                cursor = None;
            }
            continue;
        }
        if page.work.parts.len() >= 128 {
            page.next_cursor = page.work.parts.last().map(|p| p.key.clone());
            break;
        }
        let segment = edition.segment("main", vec![server::<S>(&slot, key)?]);
        let season = media::season(
            &format!("s{}", row.season),
            &row.season.to_string(),
            Some(row.season),
        );
        let part = edition.part_in(
            &season,
            &slot,
            &row.title,
            Some(&row.number.to_string()),
            vec![segment],
        );
        if seasons.insert(row.season) {
            page.work.collections.push(season);
        }
        page.work.parts.push(part);
    }
    if cursor.is_some() || page.work.parts.is_empty() {
        return Err(Fail::Stale);
    }
    Ok(page)
}

mod reference;
use reference::player_key;

pub struct Player {
    pub id: &'static str,
    pub name: &'static str,
    pub origin: &'static str,
    pub selector: &'static str,
    pub attribute: &'static str,
}

impl Player {
    pub fn selected<S: Site>(
        &self,
        req: &Request,
        handle: &str,
        provider: &str,
        episodes: fn(&str) -> Result<Vec<Episode>>,
    ) -> Result<Page> {
        if provider != service::<S>()? || req.cursor.is_some() {
            return Err(Fail::Permission);
        }
        let (slot, id) = handle
            .strip_prefix(&format!("builtin.{provider}."))
            .and_then(|s| s.split_once('.'))
            .ok_or(Fail::Permission)?;
        let work = path(id)?;
        if !routing::ROUTING.supported() {
            return Err(Fail::Unavailable);
        }
        let url = match (S::kind(&work)?, slot) {
            ("movie", "m") => format!("{}/{work}", S::BASE),
            ("series", s) if s.starts_with('s') => {
                coordinates(episodes(&work)?)
                    .map_err(|err| match err {
                        Fail::Unavailable => Fail::Stale,
                        other => other,
                    })?
                    .into_iter()
                    .find(|row| format!("s{}e{}", row.season, row.number) == slot)
                    .ok_or(Fail::Stale)?
                    .page
            }
            _ => return Err(Fail::Permission),
        };
        if !url
            .strip_prefix(S::BASE)
            .is_some_and(|p| p.starts_with('/') && !p.starts_with("//"))
        {
            return Err(Fail::Permission);
        }
        let html = get(&url)?;
        let selector = format!(
            "{}:not(:is([onclick],[data-key],[data-encrypted],[data-headers],[data-cookie],[data-referer],[data-preview],[data-trailer],.ad))",
            available(self.selector)
        );
        let mut ids = BTreeSet::new();
        for row in web::rows(&html, &selector, &[("", self.attribute)], 64)? {
            if let Some(id) = web::field(&row, 0).and_then(|v| player_key(self.origin, v)) {
                ids.insert(id);
            }
        }
        let edition = if slot == "m" {
            Edition::movie()
        } else {
            Edition::series()
        };
        let picks = self.tracks(provider, ids)?;
        routing::selected(req, edition, S::NAME, picks)
    }

    fn tracks(&self, provider: &str, ids: BTreeSet<String>) -> Result<Vec<Track>> {
        if ids.is_empty() {
            return Err(Fail::Unavailable);
        }
        let multiple = ids.len() > 1;
        ids.into_iter()
            .take(16)
            .enumerate()
            .map(|(index, id)| {
                let (key, label) = if multiple {
                    (
                        format!("{provider}.{id}"),
                        format!("{} {}", self.name, index + 1),
                    )
                } else {
                    (provider.to_owned(), self.name.to_owned())
                };
                let mut track = Track::extracted(&key, "video", &label, self.id, &id)
                    .map_err(|_| Fail::InvalidResponse)?;
                track.server = Some(self.name.into());
                track.seekable = true;
                Ok(track)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_player_only_and_no_address_in_handle() {
        let origin = "https://player.example.org";
        assert_eq!(
            player_key(origin, "https://player.example.org/embed/xyz").as_deref(),
            Some("e.xyz")
        );
        assert_eq!(
            player_key(origin, "https://player.example.org/e-42.html").as_deref(),
            Some("h.e-42")
        );
        for url in [
            "https://player.example.org.evil.test/xyz",
            "https://player.example.org/abc?other=1",
            "https://player.example.org/admin",
            "https://player.example.org/embed/a/b",
        ] {
            assert!(player_key(origin, url).is_none());
        }
    }

    #[test]
    fn same_site_mirrors_deduplicate_without_renumbering_the_identity() {
        let site = Player {
            name: "Player",
            id: "org.omnira.es.player",
            origin: "https://player.example.org",
            selector: "iframe",
            attribute: "src",
        };
        let ids = ["e.Public02", "e.Public01", "e.Public02"].map(String::from);
        let tracks = site.tracks("show", BTreeSet::from(ids)).unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].key, "show.e.Public01");
        assert_eq!(
            tracks[1].deferred_key.as_deref(),
            Some("extract/org.omnira.es.player/e.Public02")
        );
        assert_ne!(tracks[0].label, tracks[1].label);
        assert!(
            tracks
                .iter()
                .all(|t| t.url.is_none() && !t.download && !t.cast)
        );
        assert_eq!(
            site.tracks("show", ["e.Public01".into()].into()).unwrap()[0].key,
            "show"
        );
    }

    #[test]
    fn opaque_routes_cannot_expand_to_another_host() {
        for route in ["ver-serie/test", "ver-serie/test/", "ver-serie/test.html"] {
            assert_eq!(path(&root(route).unwrap()).unwrap(), route);
        }
        for wrong in ["d...", "p../test", "e.bad", "p.account", "p.login.a"] {
            assert!(path(wrong).is_err());
        }
    }

    #[test]
    fn duplicate_mobile_rows_do_not_hide_the_other_episodes() {
        let entry = |season, number, page: &str| Episode {
            season,
            number,
            title: "Ejemplo".into(),
            page: page.into(),
        };
        let ordered = coordinates(vec![
            entry(2, 3, "tres/"),
            entry(1, 1, "uno/"),
            entry(2, 3, "tres"),
            entry(2, 4, "cuatro"),
            entry(2, 4, "otro"),
            entry(1, 5, "repetido"),
            entry(1, 6, "repetido"),
        ])
        .expect("two unique public pages");
        assert_eq!(ordered.len(), 2);
        assert_eq!(ordered[0].season, 1);
        assert_eq!(ordered[1].page, "tres/");
    }

    #[test]
    fn stale_or_repeated_episode_locations_are_ambiguous() {
        let entry = |number, url: &str| Episode {
            season: 1,
            number,
            title: "Prueba".into(),
            page: url.into(),
        };
        assert!(coordinates(vec![entry(1, "a"), entry(1, "b")]).is_err());
        assert!(coordinates(vec![entry(1, "a"), entry(2, "a")]).is_err());
    }
}
