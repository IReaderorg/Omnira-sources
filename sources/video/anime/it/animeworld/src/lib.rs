// SPDX-License-Identifier: GPL-3.0-or-later
//! Public AnimeWorld index and direct servers. No cookies, site scripts,
//! client emulation or cross-site resolver calls.
use europe_video::{Fail, decode, https, identifier};
use omnira_cloud_video::renditions;
use omnira_regional_video::{
    Guest, media,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    content::{Page, Request, Track},
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::{
        Variant, Variants,
        media::Edition,
        playback::{Links, load_links},
    },
};
use serde_json::Value;
use std::collections::BTreeSet;

struct Package;
omnira_source_sdk::export_source!(Package, dispatch_variants);

const CORE: usize = 0;
const DUB: usize = 1;
const SUB: usize = 2;
const ROOT: &str = "https://www.animeworld.ac";
struct World<const VERSION: usize>;

impl Variants for Package {
    fn variants() -> Vec<Variant> {
        vec![
            Variant::extended::<Guest<Hosted<World<CORE>>, 5>>(),
            Variant::extended::<Guest<Hosted<World<DUB>>, 5>>(),
            Variant::extended::<Guest<Hosted<World<SUB>>, 5>>(),
        ]
    }
}

fn component(raw: &str) -> bool {
    identifier(raw) && !raw.contains('.')
}

fn article(raw: &str) -> Option<(&str, &str)> {
    let (name, id) = raw.strip_prefix("play/")?.split_once('.')?;
    (component(name) && component(id) && name.len() + id.len() <= 132).then_some((name, id))
}

fn path(href: &str) -> Option<&str> {
    let href = href.strip_prefix(ROOT).unwrap_or(href).strip_prefix('/')?;
    let name = href.split(['/', '?']).nth(1)?;
    let key = href.get(..5 + name.len())?;
    article(key)?;
    Some(key)
}

fn acceptable(mode: usize, dub: bool) -> bool {
    mode == CORE || (mode == DUB) == dub
}

fn page<const MODE: usize>(html: &str, top: bool, n: u32) -> Result<BookPage> {
    let cards = if top {
        rows(
            html,
            "div.row .content",
            &[
                ("a", "href"),
                ("div.info > div.main > a", ""),
                ("a img", "src"),
                ("div.type .dub", "class"),
                ("a img", "data-src"),
            ],
            256,
        )?
    } else {
        rows(
            html,
            ".film-list > .item",
            &[
                ("a.name", "href"),
                ("a.name", ""),
                ("a.poster img", "src"),
                ("div.status .dub", "class"),
                ("a.poster img", "data-src"),
            ],
            256,
        )?
    };
    let mut seen = BTreeSet::new();
    let mut result = web::empty();
    for row in cards {
        let Some(key) = field(&row, 0).and_then(path) else {
            continue;
        };
        let Some(name) = field(&row, 1) else { continue };
        let dub = field(&row, 3).is_some();
        if !acceptable(MODE, dub) || !seen.insert(key.to_owned()) {
            continue;
        }
        // Preserve the operator's (ITA) suffix for homonymous editions.
        if let Some(mut item) = web::item::<World<MODE>>(key, name, field(&row, 4)) {
            if item.cover_url.is_none() {
                item.cover_url =
                    web::item::<World<MODE>>(key, name, field(&row, 2)).and_then(|b| b.cover_url);
            }
            result.books.push(item);
        }
    }
    if !top {
        let total = rows(html, "#paging-form span.total", &[("", "")], 1)?;
        result.has_next_page = total
            .first()
            .and_then(|r| field(r, 0))
            .and_then(|v| v.parse::<u32>().ok())
            .is_some_and(|max| n < max);
    }
    Ok(result)
}

fn edition(html: &str, mode: usize) -> Result<Option<bool>> {
    let data = rows(
        html,
        ".widget.info .meta dt, .widget.info .meta dd",
        &[("", "")],
        96,
    )?;
    let mut found = None;
    for pair in data.windows(2) {
        if field(&pair[0], 0).is_some_and(|s| s.contains("Audio"))
            && let Some(raw) = field(&pair[1], 0)
        {
            let dub = match raw {
                "Italiano" => true,
                "Giapponese" => false,
                _ => continue,
            };
            if !acceptable(mode, dub) || found.is_some_and(|v| v != dub) {
                return Err(Fail::Stale);
            }
            found = Some(dub);
        }
    }
    if mode != CORE && found.is_none() {
        return Err(Fail::Unavailable);
    }
    Ok(found)
}

const PUBLIC: &str = concat!(
    ":not([hidden],[data-locked],[data-premium],[data-drm],[data-license],",
    "[data-token],[data-protected],[data-headers],.disabled,.locked,.premium)"
);

fn controls(body: &str, primary: bool) -> Result<Vec<web::Row>> {
    let server = if primary {
        "[data-name='9']"
    } else {
        "[data-name]"
    };
    let selector = format!(
        ".widget.servers > .widget-body > .server{server}{PUBLIC} .episode{PUBLIC} a{PUBLIC}"
    );
    rows(
        body,
        &selector,
        &[("", "data-episode-num"), ("", "data-id")],
        512,
    )
}

fn entries(raw: &str, body: &str) -> Result<Vec<Episode>> {
    let (slug, show) = article(raw).ok_or(Fail::Permission)?;
    let mut seen = BTreeSet::new();
    let mut result = vec![];
    // Keep each selector within the host limit. A protected enclosing
    // widget makes all controls within it ineligible, even a clear anchor.
    let blocked = PUBLIC.replacen(":not(", ":is(", 1);
    let forbidden = format!(".widget.servers{blocked}, .widget.servers > .widget-body{blocked}");
    if !rows(body, &forbidden, &[("", "class")], 16)?.is_empty() {
        return Ok(vec![]);
    }
    let mut binding = std::collections::BTreeMap::new();
    for row in controls(body, false)? {
        if let Some(id) = field(&row, 1) {
            let number = field(&row, 0).and_then(|s| s.parse::<u32>().ok());
            binding
                .entry(id.to_owned())
                .and_modify(|prior| {
                    if *prior != number {
                        *prior = None
                    }
                })
                .or_insert(number);
        }
    }
    for row in controls(body, true)? {
        let Some(n) = field(&row, 0)
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| *n <= 999_999)
        else {
            continue;
        };
        let Some(id) = field(&row, 1).filter(|s| component(s) && s.len() <= 48) else {
            continue;
        };
        if binding.get(id) != Some(&Some(n)) {
            continue;
        }
        let target = format!("watch/{slug}/{show}/{n}/{id}");
        if web::route(&target).is_err() || !seen.insert((n, id.to_owned())) {
            continue;
        }
        result.push(Episode {
            target,
            title: format!("Episodio {n}"),
            number: Some(n),
            season: None,
        });
    }
    Ok(result)
}

fn selected(raw: &str) -> Option<(String, u32, &str)> {
    let mut fields = web::route(raw).ok()?.strip_prefix("watch/")?.split('/');
    let path = format!("play/{}.{}", fields.next()?, fields.next()?);
    article(&path)?;
    let raw_number = fields.next()?;
    let n = raw_number.parse::<u32>().ok()?;
    let id = fields.next()?;
    (n <= 999_999
        && n.to_string() == raw_number
        && id.len() <= 48
        && component(id)
        && fields.next().is_none())
    .then_some((path, n, id))
}

// Retain server 9 as the persisted anchor. A mirror cannot replace an
// expired anchor or refer to more than one episode on the refreshed page.
fn servers(rows: &[web::Row], n: u32, anchor: &str) -> Result<Vec<String>> {
    let mut rejected = BTreeSet::new();
    let mut candidates = Vec::new();
    for row in rows {
        let Some(id) = field(row, 1).filter(|s| component(s) && s.len() <= 48) else {
            continue;
        };
        if field(row, 0).and_then(|s| s.parse::<u32>().ok()) != Some(n) {
            rejected.insert(id);
        } else {
            candidates.push(id);
        }
    }
    if rejected.contains(anchor) || !candidates.contains(&anchor) {
        return Err(Fail::Stale);
    }
    // One article and up to three same-origin info responses.
    let mut result = vec![anchor.to_owned()];
    for id in candidates {
        if !rejected.contains(id) && !result.iter().any(|s| s == id) {
            result.push(id.to_owned());
            if result.len() == 3 {
                break;
            }
        }
    }
    Ok(result)
}

fn public(row: &Value) -> bool {
    row.is_object()
        && renditions::direct(row)
        && [
            "premium",
            "token",
            "accessToken",
            "protected",
            "requiresLogin",
            "requiresAuth",
            "locked",
            "isDrm",
            "isEncrypted",
            "referrer",
            "adult",
            "paid",
            "private",
            "blocked",
            "restricted",
        ]
        .iter()
        .all(|k| row[*k].is_null() || row[*k] == false)
}

fn matches_id(value: &Value, id: &str) -> bool {
    match value {
        Value::Null => true,
        Value::String(s) => s == id,
        Value::Number(n) => n.is_u64() && n.to_string() == id,
        _ => false,
    }
}

fn bound_to(payload: &Value, id: &str, number: u32) -> bool {
    matches_id(&payload["episodeId"], id) && matches_id(&payload["episodeNum"], &number.to_string())
}

fn captions(payload: &Value, id: &str, number: u32, video: &Track) -> Vec<Track> {
    let Some(subs) = payload["subtitles"]
        .as_array()
        .filter(|rows| rows.len() <= 16)
    else {
        return vec![];
    };
    let Some(host) = video
        .url
        .as_deref()
        .and_then(|url| url.strip_prefix("https://"))
        .and_then(|url| url.split_once('/'))
        .map(|(h, _)| h)
    else {
        return vec![];
    };
    let mut result = vec![];
    for row in subs {
        if !public(row)
            || !bound_to(row, id, number)
            || (!row["target"].is_null() && row["target"] != "AnimeWorld")
        {
            continue;
        }
        let Some(url) = row["src"].as_str().and_then(https) else {
            continue;
        };
        if !url
            .strip_prefix("https://")
            .is_some_and(|tail| tail.starts_with(&format!("{host}/")))
            || (!row["url"].is_null() && row["url"] != url)
        {
            continue;
        }
        if !row["srclang"].is_null() && !row["lang"].is_null() && row["srclang"] != row["lang"] {
            continue;
        }
        let Some(lang) = row["lang"].as_str().or_else(|| row["srclang"].as_str()) else {
            continue;
        };
        let Some(mut track) = media::caption(url, lang, row["type"].as_str()) else {
            continue;
        };
        track.server = video.server.clone();
        track.edition = video.edition.clone();
        track.key.push_str(&format!(":{id}"));
        result.push(track);
    }
    result
}

fn playback(payload: &Value, id: &str, number: u32, dub: Option<bool>) -> Result<Track> {
    if !matches_id(&payload["id"], id) || !bound_to(payload, id, number) {
        return Err(Fail::Stale);
    }
    if !public(payload) || payload["target"].as_str() != Some("AnimeWorld") {
        return Err(Fail::Unavailable);
    }
    let url = payload["grabber"]
        .as_str()
        .and_then(https)
        .ok_or(Fail::Unavailable)?;
    let quality = payload["name"].as_str().and_then(media::quality);
    let language = dub.map(|v| if v { "it" } else { "ja" });
    let mut v = media::video(url, None, "AnimeWorld", quality, None, language, id)
        .ok_or(Fail::Unavailable)?;
    v.edition = dub.map(|v| {
        if v {
            "Dub ITA".into()
        } else {
            "Sub ITA".into()
        }
    });
    Ok(v)
}

impl<const MODE: usize> Web for World<MODE> {
    const ID: &'static str = [
        "org.omnira.it.animeworld",
        "org.omnira.it.animeworlddub",
        "org.omnira.ja.animeworldsub",
    ][MODE];
    const STEPS: Option<web::steps::Handler> = Some(Self::stepped);
    const KEY: &'static str = ["animeworld", "animeworlddub", "animeworldsub"][MODE];
    const NAME: &'static str = ["AnimeWorld", "AnimeWorld Dub", "AnimeWorld Sub"][MODE];
    const LANG: &'static str = ["it", "it", "ja"][MODE];
    const BASE: &'static str = ROOT;
    const INFO: &'static str =
        "Anime, film e OVA. Episodi AnimeWorld disponibili direttamente in chiaro.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("ongoing", "In Corso"),
        ("latest", "Ultimi aggiunti"),
        ("popular", "Più Visti"),
        ("top", "Top 100 Anime"),
    ];

    fn catalog_path(path: &str) -> Result<&str> {
        article(path).map(|_| path).ok_or(Fail::Permission)
    }

    fn kind(path: &str) -> Result<&'static str> {
        Self::catalog_path(path)?;
        Ok("anime")
    }

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let language = ["", "language=it&", "language=jp&"][MODE];
        let top = section == "top";
        let mut path = match section {
            "ongoing" => format!("filter?status=0&{language}sort=1"),
            "latest" => format!("filter?{language}sort=1"),
            "popular" => format!("filter?{language}sort=6"),
            "top" if n != 1 => return Ok(web::empty()),
            "top" if MODE == DUB => "tops/dubbed?sort=1".into(),
            "top" => "tops/all?sort=1".into(),
            _ => return Err(Fail::Unsupported),
        };
        if n > 1 {
            path.push_str(&format!("&page={n}"));
        }
        let html = web::fetch::<Self>(&format!("{ROOT}/{path}&d=1"))?;
        page::<MODE>(&html, top, n)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        let q = encode_query_component(query.trim());
        let mut url = format!("{ROOT}/filter?sort=0&keyword={q}");
        if n > 1 {
            url.push_str(&format!("&page={n}"));
        }
        page::<MODE>(&web::fetch::<Self>(&url)?, false, n)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        for row in rows(body, "link[rel=canonical]", &[("", "href")], 4)? {
            if field(&row, 0).and_then(self::path) != Some(path) {
                return Err(Fail::Stale);
            }
        }
        edition(body, MODE)?;
        let mut details = web::info::<Self>(
            path,
            body,
            &[
                ("div.widget.info .title", ""),
                ("div.widget.info .desc", ""),
                (".thumb img", "data-src"),
                ("meta[property='og:title']", "content"),
                (".thumb img", "src"),
            ],
            Some("div.widget.info .meta a[href*='/genre/']"),
        )?;
        if details.cover_url.is_none() {
            let fallback = rows(
                body,
                "html",
                &[
                    (".thumb img", "src"),
                    ("head meta[property='og:image']", "content"),
                ],
                1,
            )?;
            if let Some(row) = fallback.first() {
                details.cover_url = (0..2).find_map(|i| {
                    web::item::<Self>(path, &details.title, field(row, i))?.cover_url
                });
            }
        }
        if details
            .genres
            .iter()
            .any(|g| g.eq_ignore_ascii_case("hentai"))
        {
            return Err(Fail::Unavailable);
        }
        if let Some(label) = details.title.strip_suffix(" (ITA)")
            && MODE == DUB
        {
            details.title = label.to_owned();
        }
        Ok(details)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        Self::details(path, html)?;
        entries(path, html)
    }

    fn playable(target: &str) -> bool {
        selected(target).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        // Saved selections and non-negotiating hosts keep one article GET
        // and exactly one info lookup, even when other servers appear.
        Self::choose(req, edition, target, 2)
    }
}

impl<const MODE: usize> World<MODE> {
    fn stepped(
        req: &Request,
        edition: Edition<'_>,
        target: &str,
        pages: &mut web::steps::Pages,
    ) -> Result<Page> {
        // Dispatch has verified the negotiated handle. The dotted article
        // and episode info query are not generic player tabs. Construct both
        // locally from validated components, with the smaller of the host
        // budget and three distinct IDs from this exact episode.
        Self::choose(req, edition, target, pages.remaining())
    }

    fn choose(req: &Request, edition: Edition<'_>, target: &str, budget: usize) -> Result<Page> {
        if edition.work_kind != "anime" || budget < 2 {
            return Err(Fail::Permission);
        }
        load_links(req, edition, Self::NAME, |_, _, links| {
            Self::resolve_servers(target, budget - 1, links)?;
            Ok(None)
        })
    }

    fn resolve_servers(target: &str, limit: usize, links: &mut Links) -> Result<()> {
        let (path, number, id) = selected(target).ok_or(Fail::Permission)?;
        let html = web::fetch::<Self>(&format!("{ROOT}/{path}"))?;
        if !Self::episodes(&path, &html)?
            .iter()
            .any(|row| row.target == target)
        {
            return Err(Fail::Stale);
        }
        let dub = edition(&html, MODE)?;
        let mut seen = BTreeSet::new();
        let mut first_error = None;
        let mut sidecars = vec![];
        for server in servers(&controls(&html, false)?, number, id)?
            .into_iter()
            .take(limit)
        {
            let url = format!("{ROOT}/api/episode/info?id={server}");
            let result = web::fetch::<Self>(&url)
                .and_then(|body| decode(&body))
                .and_then(|payload| {
                    let video = playback(&payload, &server, number, dub)?;
                    let subs = captions(&payload, &server, number, &video);
                    Ok((video, subs))
                });
            match result {
                Ok((track, subs)) => {
                    sidecars.extend(subs);
                    if seen.insert(track.url.clone()) {
                        links.add(track)?;
                    }
                }
                Err(
                    err @ (Fail::InvalidResponse
                    | Fail::Removed
                    | Fail::Unavailable
                    | Fail::Stale
                    | Fail::Network),
                ) => {
                    first_error.get_or_insert(err);
                }
                // Never continue past a challenge, a rate limit or an access denial.
                Err(err) => return Err(err),
            }
        }
        if seen.is_empty() {
            return Err(first_error.unwrap_or(Fail::Unavailable));
        }
        let mut captions = BTreeSet::new();
        for track in sidecars {
            if captions.insert(track.key.clone()) && seen.insert(track.url.clone()) {
                links.add(track)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keep_the_exact_show_and_episode_identifiers() {
        let key =
            path("/play/series.14/sub-id").expect("parse the series and subtitle identifiers");
        assert_eq!(
            selected("watch/series/14/2/slot"),
            Some((key.to_owned(), 2, "slot"))
        );
        for raw in [
            "watch/series/14/2",
            "watch/series/14/2/slot?other",
            "watch/series/14/2/a/b",
            "watch/series/14/02/slot",
        ] {
            assert!(selected(raw).is_none());
        }
        assert!(path("https://other.example.org/play/series.14").is_none());
    }

    #[test]
    fn mirror_ids_must_be_unique_to_the_selected_episode() {
        let control = |n: &str, id: &str| vec![Some(n.to_owned()), Some(id.to_owned())];
        let rows = [
            control("3", "other"),
            control("4", "other"),
            control("3", "backup"),
            control("3", "backup"),
            control("3", "anchor"),
            control("3", "second"),
            control("3", "fourth"),
        ];
        assert_eq!(
            servers(&rows, 3, "anchor").expect("valid primary"),
            ["anchor", "backup", "second"]
        );
        assert!(servers(&rows, 3, "other").is_err());
        assert!(servers(&rows, 3, "missing").is_err());
    }

    #[test]
    fn sidecar_language_and_identity_are_bound_to_a_public_episode() {
        let payload = json!({"target":"AnimeWorld","id":"slot","grabber":"https://media.example.org/a.mp4","subtitles":[
            {"src":"https://media.example.org/a.vtt","lang":"it"},
            {"src":"https://media.example.org/b.vtt","lang":"fr","srclang":"it"},
            {"src":"https://media.example.org/c.vtt","lang":"fr","episodeId":"other"},
            {"src":"https://other.example.org/d.vtt","lang":"fr"},
            {"src":"https://media.example.org/locked.vtt","lang":"en","premium":true}
        ]});
        let video = playback(&payload, "slot", 3, Some(false)).expect("public video");
        let sub = captions(&payload, "slot", 3, &video);
        assert_eq!(sub.len(), 1);
        assert_eq!(sub[0].language.as_deref(), Some("it"));
    }
    #[test]
    fn decline_an_embedded_or_protected_response() {
        let mut row = json!({"target":"AnimeWorld","grabber":"https://media.example.org/1.mp4"});
        playback(&row, "slot", 3, Some(true))
            .expect("accept the clear AnimeWorld video before applying restrictions");
        row["drm"] = true.into();
        assert!(playback(&row, "slot", 3, Some(true)).is_err());
        row["drm"] = false.into();
        row["target"] = "Other".into();
        assert!(playback(&row, "slot", 3, Some(true)).is_err());
    }
}
