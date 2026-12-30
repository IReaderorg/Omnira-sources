// SPDX-License-Identifier: GPL-3.0-or-later
//! Public AnimeWorld index and direct server. No cookies, site scripts,
//! client emulation or cross-site resolver calls.
use europe_video::{Fail, decode, https, identifier};
use omnira_cloud_video::renditions;
use omnira_regional_video::{
    Guest, media,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::{Variant, Variants, playback::Links},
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
            Variant::extended::<Guest<Hosted<World<CORE>>, 2>>(),
            Variant::extended::<Guest<Hosted<World<DUB>>, 2>>(),
            Variant::extended::<Guest<Hosted<World<SUB>>, 2>>(),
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
        if let Some(item) = web::item::<World<MODE>>(key, name, field(&row, 2)) {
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

fn entries(raw: &str, body: &str) -> Result<Vec<Episode>> {
    let (slug, show) = article(raw).ok_or(Fail::Permission)?;
    let mut seen = BTreeSet::new();
    let mut result = vec![];
    for row in rows(
        body,
        ".widget.servers > .widget-body .server[data-name='9'] .episode a",
        &[("", "data-episode-num"), ("", "data-id")],
        512,
    )? {
        let Some(n) = field(&row, 0)
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| *n <= 999_999)
        else {
            continue;
        };
        let Some(id) = field(&row, 1).filter(|s| component(s) && s.len() <= 48) else {
            continue;
        };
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

fn selected(raw: &str) -> Option<(String, &str)> {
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
    .then_some((path, id))
}

fn playback(payload: &Value, id: &str, dub: Option<bool>, links: &mut Links) -> Result<()> {
    if let Some(got) = payload["id"].as_str()
        && got != id
    {
        return Err(Fail::Stale);
    }
    if !renditions::direct(payload)
        || payload["target"].as_str() != Some("AnimeWorld")
        || [
            "premium",
            "protected",
            "requiresLogin",
            "requiresAuth",
            "locked",
            "isDrm",
            "isEncrypted",
            "referrer",
            "adult",
        ]
        .iter()
        .any(|k| !payload[*k].is_null() && payload[*k] != false)
    {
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
    links.add(v)?;
    Ok(())
}

impl<const MODE: usize> Web for World<MODE> {
    const ID: &'static str = [
        "org.omnira.it.animeworld",
        "org.omnira.it.animeworlddub",
        "org.omnira.ja.animeworldsub",
    ][MODE];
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
        edition(body, MODE)?;
        let mut details = web::info::<Self>(
            path,
            body,
            &[
                ("div.widget.info .title", ""),
                ("div.widget.info .desc", ""),
                (".thumb img", "src"),
            ],
            Some("div.widget.info .meta a[href*='/genre/']"),
        )?;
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

    fn load(target: &str, links: &mut Links) -> Result<()> {
        let (path, id) = selected(target).ok_or(Fail::Permission)?;
        let html = web::fetch::<Self>(&format!("{ROOT}/{path}"))?;
        if !Self::episodes(&path, &html)?
            .iter()
            .any(|row| row.target == target)
        {
            return Err(Fail::Stale);
        }
        let dub = edition(&html, MODE)?;
        let body = web::fetch::<Self>(&format!("{ROOT}/api/episode/info?id={id}"))?;
        playback(&decode(&body)?, id, dub, links)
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
            Some((key.to_owned(), "slot"))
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
    fn decline_an_embedded_or_protected_response() {
        let mut row = json!({"target":"AnimeWorld","grabber":"https://media.example.org/1.mp4"});
        let mut links = Links::default();
        playback(&row, "slot", Some(true), &mut links)
            .expect("accept the clear AnimeWorld video before applying restrictions");
        row["drm"] = true.into();
        assert!(playback(&row, "slot", Some(true), &mut links).is_err());
        row["drm"] = false.into();
        row["target"] = "Other".into();
        assert!(playback(&row, "slot", Some(true), &mut links).is_err());
    }
}
