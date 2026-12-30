// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::Players;
use film_controls::coordinate::excluded;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_regional_video::{episode, routing};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
#[path = "../../../../../../templates/bigbull_public/src/anime_mirror.rs"]
mod anime_mirror;
use film_controls::{PASSIVE, frames::local_page};
use std::collections::{BTreeMap, BTreeSet};

fn work(raw: &str) -> Option<&str> {
    let slug = web::route(raw)
        .ok()?
        .strip_prefix("anime/")?
        .trim_end_matches('/');
    (!slug.contains('/') && slug.len() <= 130 && !excluded(slug)).then_some(slug)
}

fn cards(url: &str, n: u32) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let mut page = web::catalog::<Registration>(
        &html,
        "div.listupd article.bs",
        &[
            ("div.bsx a", "href"),
            ("div.tt h2", ""),
            ("div.limit img", "data-src"),
            ("div.bsx a", "title"),
            ("div.limit img", "src"),
        ],
        n < 1000,
    )?;
    page.books.retain(|v| !excluded(&v.title));
    page.has_next_page &= !page.books.is_empty();
    Ok(page)
}

fn target(raw: &str) -> Option<String> {
    let (slot, path) = web::route(raw).ok()?.split_once('/')?;
    let (slug, _) = path.split_once('/')?;
    let (number, shape) = slot.split_once('-')?;
    let suffix = match shape {
        "p" => "",
        "d" => "/",
        _ => return None,
    };
    let path = format!("anime/{slug}{suffix}");
    work(&path)?;
    if number != "film" {
        let n = number.strip_prefix('e')?.parse::<u32>().ok()?;
        if !(1..=999_999).contains(&n) || number != format!("e{n}") {
            return None;
        }
    }
    Some(path)
}

struct Entry {
    episode: Episode,
    url: String,
}

fn index(path: &str, body: &str) -> Result<Vec<Entry>> {
    work(path).ok_or(Failure::Permission)?;
    let details = Registration::details(path, body)?;
    let info = rows(body, "div.spe span", &[("", "")], 128)?;
    let types = info
        .iter()
        .filter_map(|row| field(row, 0)?.split_once("Tipe:").map(|v| v.1.trim()))
        .collect::<BTreeSet<_>>();
    if types.len() > 1 || types.contains("Live Action") {
        return Err(Failure::Unsupported);
    }
    let film = types.contains("Movie");
    let cards = rows(
        body,
        "div.eplister ul li:not([hidden],[data-locked],[data-premium],.locked)",
        &[
            (
                "a[href]:not([data-locked],[data-premium],[aria-disabled=true],.locked)",
                "href",
            ),
            ("div.epl-num", ""),
        ],
        512,
    )?;
    let mut found = BTreeMap::new();
    let mut pages = BTreeSet::new();
    let make = |url: &str, number: Option<u32>| -> Result<Entry> {
        let tag = number.map_or_else(|| "film".to_owned(), |n| format!("e{n}"));
        let slug = work(path).ok_or(Failure::Permission)?;
        let shape = if path.ends_with('/') { "d" } else { "p" };
        let key = if let Some(tail) = url.strip_prefix(slug).and_then(|v| v.strip_prefix('-')) {
            format!("{tag}-{shape}/{slug}/rel/{tail}")
        } else {
            format!("{tag}-{shape}/{slug}/abs/{url}")
        };
        web::route(&key)?;
        Ok(Entry {
            episode: Episode {
                target: key,
                title: number.map_or_else(|| details.title.clone(), |n| format!("Episode {n}")),
                number,
                season: None,
            },
            url: url.to_owned(),
        })
    };
    if film && cards.is_empty() {
        return Ok(vec![make(path, None)?]);
    }
    if film && cards.len() != 1 {
        return Err(Failure::Stale);
    }
    for row in cards {
        let Some(url) = field(&row, 0).and_then(|v| local_page::<Registration>(v, path)) else {
            continue;
        };
        let n = if film {
            None
        } else {
            let Some(index) = field(&row, 1).and_then(episode_number) else {
                continue;
            };
            Some(index)
        };
        if !pages.insert(url.to_owned()) || found.insert(n, make(url, n)?).is_some() {
            return Err(Failure::Stale);
        }
    }
    Ok(found.into_values().collect())
}

fn episode_number(text: &str) -> Option<u32> {
    let mut pieces = text.split_whitespace();
    let first = pieces.next()?;
    let digits = if first.eq_ignore_ascii_case("episode") || first.eq_ignore_ascii_case("ep") {
        pieces.next()?
    } else {
        first
    };
    if pieces.next().is_some() {
        return None;
    }
    episode::number(digits)
}

fn players(body: &str) -> Result<Players> {
    let mut choices = anime_mirror::choices(body, "div.player-embed")?;
    let selector = format!("div.soraurlx a[href]{PASSIVE}");
    for row in rows(body, &selector, &[("", "href"), ("", "")], 64)? {
        if let Some(url) = field(&row, 0) {
            choices.push(url, field(&row, 1).unwrap_or(""), Edition::anime(), None);
        }
    }
    Ok(choices)
}

fn selected(page: &str, body: &str, number: Option<u32>) -> Result<Vec<Track>> {
    let denied = ".locked,[hidden],[data-private],[data-requires-login],[data-premium],[data-locked],[data-protected],[data-drm],[data-headers]";
    let gate = format!(
        ":is({denied}) :is(div.player-embed,div.soraurlx,select.mirror), :is(div.player-embed,div.soraurlx,select.mirror):is({denied})"
    );
    if !rows(body, &gate, &[("", "class")], 1)?.is_empty() {
        return Err(Failure::Unavailable);
    }
    for row in rows(body, "h1.entry-title", &[("", "")], 4)? {
        if let Some(title) = field(&row, 0) {
            if excluded(title) {
                return Err(Failure::Permission);
            }
            if !episode::agrees((None, number), &[title]) {
                return Err(Failure::Stale);
            }
        }
    }
    // The same visible player may advertise both combined HTML5 media
    // and installed mirrors. Missing direct video leaves the mirrors intact.
    let mut tracks = Vec::new();
    const PLAYER: &str = "div.player-embed video";
    let blocked = format!(
        "div.player-embed :is({denied}) video, div.player-embed :is(video,source,track):is({denied})"
    );
    if rows(body, &blocked, &[("", "src")], 1)?.is_empty()
        && rows(body, PLAYER, &[("", "src")], 2)?.len() == 1
    {
        let direct = match number {
            Some(number) => web::html5_for_episode(
                page,
                body,
                Registration::NAME,
                PLAYER,
                number,
                episode::explicit,
            )
            .map(|media| media.tracks),
            None => web::html5_tracks(page, body, Registration::NAME, PLAYER),
        };
        tracks = match direct {
            Ok(items) => items,
            Err(Failure::Unavailable) => vec![],
            Err(e) => return Err(e),
        };
        tracks.retain(|track| {
            track.url.as_deref().is_some_and(|url| {
                !film_controls::services::public_player_origin(url)
                    && !url.contains(['?', '#', '%', '@'])
                    && !excluded(url)
                    && !url.split('/').any(|v| matches!(v, "." | ".."))
            })
        });
        if !tracks.iter().any(|track| track.kind == "video") {
            tracks.clear();
        }
    }
    tracks.extend(players(body)?.into_tracks());
    Ok(tracks)
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.id.nekokun";
    const KEY: &'static str = "nekokun";
    const BASE: &'static str = "https://nekokun.my.id";
    const LANG: &'static str = "id";
    const NAME: &'static str = "Nekokun";
    const INFO: &'static str =
        "Pilih episode anime dan pemutar yang telah disetujui untuk menonton.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Terbaru"),
        ("popular", "Populer"),
        ("update", "Pembaruan"),
        ("completed", "Selesai"),
        ("ongoing", "Sedang Tayang"),
        ("fantasy", "Fantasy"),
        ("action", "Action"),
        ("comedy", "Comedy"),
        ("shounen", "Shounen"),
        ("adventure", "Adventure"),
        ("romance", "Romance"),
        ("school", "School"),
        ("drama", "Drama"),
        ("isekai", "Isekai"),
        ("seinen", "Seinen"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let mut path = match section {
            "latest" | "update" => format!("anime/?status=&type=&order={section}"),
            "popular" => "anime/?sub=&order=popular".to_owned(),
            "completed" | "ongoing" => format!("anime/?status={section}&sub=&order="),
            genre if Self::LISTS.iter().any(|s| s.0 == genre) => format!("genres/{genre}/"),
            _ => return Err(Failure::Permission),
        };
        if n > 1 {
            if path.contains('?') {
                path.push_str(&format!("&page={n}"));
            } else {
                path.push_str(&format!("page/{n}/"));
            }
        }
        cards(&format!("{}/{path}", Self::BASE), n)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if excluded(query) {
            return Ok(web::empty());
        }
        let page = if n == 1 {
            String::new()
        } else {
            format!("page/{n}/")
        };
        let q = omnira_source_sdk::simple::encode_query_component(query);
        cards(&format!("{}/{page}?s={q}", Self::BASE), n)
    }

    fn kind(path: &str) -> Result<&'static str> {
        work(path).map(|_| "anime").ok_or(Failure::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            body,
            &[
                ("h1.entry-title", ""),
                ("div.entry-content p", ""),
                ("div.thumb img", "data-src"),
                ("meta[property='og:title']", "content"),
                ("div.thumb img", "src"),
            ],
            Some("div.genxed a"),
        )?;
        if excluded(&info.title) || info.genres.iter().any(|g| excluded(g)) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        Ok(index(path, body)?
            .into_iter()
            .map(|entry| entry.episode)
            .collect())
    }

    fn playable(raw: &str) -> bool {
        target(raw).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, raw: &str) -> Result<Page> {
        if edition.work_kind != "anime" {
            return Err(Failure::Permission);
        }
        let path = target(raw).ok_or(Failure::Permission)?;
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let entry = index(&path, &body)?
            .into_iter()
            .find(|v| v.episode.target == raw)
            .ok_or(Failure::Stale)?;
        let episode = if entry.url == path {
            body
        } else {
            web::fetch::<Self>(&format!("{}/{}", Self::BASE, entry.url))?
        };
        let page = format!("{}/{}", Self::BASE, entry.url);
        routing::selected(
            req,
            edition,
            Self::NAME,
            selected(&page, &episode, entry.episode.number)?,
        )
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 5>);

#[cfg(test)]
mod tests {
    use super::anime_mirror::frame;
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    #[test]
    fn exact_numbers_only() {
        assert_eq!(super::episode_number("Episode 02"), Some(2));
        for bad in ["2-4", "Episode 05 and 06", "Ep 4.5", "1080p", "0"] {
            assert_eq!(super::episode_number(bad), None);
        }
    }

    #[test]
    fn ordinary_literal_mirror_with_no_embedded_code_only() {
        let html = "<iframe src=\"https://player.example.org/embed/abc\"></iframe>";
        assert_eq!(frame(&STANDARD.encode(html)).as_deref(), Some(html));
        for raw in [
            "<script></script>",
            "<iframe srcdoc='text'></iframe>",
            "<iframe src='x' onload='other()'></iframe>",
            "<iframe src='x'></iframe><iframe src='y'></iframe>",
        ] {
            assert!(frame(&STANDARD.encode(raw)).is_none());
        }
    }
}
