// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{
    Players,
    api::{expiry, name, parse, public},
};
use film_controls::{PASSIVE, coordinate::excluded, frames::local_page};
use omnira_regional_video::{
    Guest, routing,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn series(raw: &str) -> Option<&str> {
    let path = web::route(raw).ok()?;
    if path.len() > 128 || excluded(path) || path.contains("bolum-") {
        return None;
    }
    local_page::<Registration>(&format!("/{path}"), "")?;
    Some(path)
}

fn number(n: &str) -> Option<u32> {
    n.parse::<u32>()
        .ok()
        .filter(|i| (1..=999999).contains(i) && n == i.to_string())
}

fn part(path: &str) -> Option<(&str, u32)> {
    let (show, ep) = web::route(path)
        .ok()?
        .trim_end_matches('/')
        .rsplit_once("/bolum-")?;
    Some((series(show)?, number(ep)?))
}

fn target(raw: &str) -> Option<(&str, String)> {
    let (shape, path) = raw.split_once('/')?;
    let (show, _) = part(path)?;
    let suffix = match shape {
        "p" => "",
        "d" => "/",
        _ => return None,
    };
    Some((path, format!("{show}{suffix}")))
}

fn later_page(href: &str, current: u32) -> bool {
    let Some((path, query)) = href.split_once('?') else {
        return false;
    };
    if !matches!(
        path.strip_prefix(Registration::BASE).unwrap_or(path),
        "" | "/seriler" | "/seriler/"
    ) {
        return false;
    }
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix("page="))
        .and_then(number)
        .is_some_and(|n| n > current)
}

fn catalog(url: &str, n: Option<u32>) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let more = if let Some(page) = n {
        rows(&html, "a.page-link[href]", &[("", "href")], 64)?
            .iter()
            .filter_map(|r| field(r, 0))
            .any(|s| later_page(s, page))
    } else {
        false
    };
    let mut out = web::catalog::<Registration>(
        &html,
        "a.anime-card",
        &[
            ("", "href"),
            (".seri-title", ""),
            ("img", "data-src"),
            ("", "aria-label"),
            ("img", "src"),
        ],
        more,
    )?;
    out.books.retain(|v| !excluded(&v.title));
    Ok(out)
}

fn servers(data: &Value) -> Result<Players> {
    if !public(data) {
        return Err(Failure::Unavailable);
    }
    let parent = expiry(data).ok_or(Failure::InvalidResponse)?;
    let subs = data["fansubs"]
        .as_array()
        .filter(|s| s.len() <= 64)
        .ok_or(Failure::Unavailable)?;
    let mut choices = Players::default();
    let mut seen = BTreeSet::new();
    for group in subs.iter().filter(|r| public(r)) {
        let Some(group_limit) = expiry(group) else {
            continue;
        };
        let Some(options) = group["players"].as_array().filter(|a| a.len() <= 64) else {
            continue;
        };
        for row in options.iter().filter(|r| public(r)) {
            if row
                .get("embeddable")
                .is_some_and(|flag| flag.as_bool() != Some(true))
            {
                continue;
            }
            let Some(raw) = ["embed_url", "original_url"]
                .into_iter()
                .find_map(|s| row[s].as_str().map(str::trim).filter(|s| !s.is_empty()))
            else {
                continue;
            };
            let Some(end) = expiry(row) else { continue };
            if !raw.starts_with("https://") || !seen.insert(raw) {
                continue;
            }
            let hint = row["provider"].as_str().and_then(name).unwrap_or("");
            choices.push(
                raw,
                hint,
                Edition::anime(),
                end.into_iter().chain(group_limit).chain(parent).min(),
            );
            if seen.len() == 10 {
                return Ok(choices);
            }
        }
    }
    Ok(choices)
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.tr.animetr";
    const KEY: &'static str = "animetr";
    const BASE: &'static str = "https://animetr.co";
    const LANG: &'static str = "tr";
    const NAME: &'static str = "AnimeTR";
    const INFO: &'static str =
        "Anime dizileri, seçilen sezonlar ve yayımlanan fansub oynatıcıları.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Son Eklenenler"),
        ("popular", "Popüler"),
        ("complete", "Tamamlananlar"),
        ("score", "Puanı Yüksek"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let args = match section {
            "latest" => "",
            "popular" => "sortOrder=views&",
            "complete" => "status=tamam&",
            "score" => "sortOrder=score&",
            _ => return Err(Failure::Unsupported),
        };
        catalog(&format!("{}/seriler?{args}page={n}", Self::BASE), Some(n))
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        catalog(
            &web::query(&format!("{}/seriler", Self::BASE), "title", term)?,
            None,
        )
    }

    fn kind(path: &str) -> Result<&'static str> {
        series(path).map(|_| "anime").ok_or(Failure::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            body,
            &[
                ("h1", ""),
                ("p.text-body.text-break", ""),
                ("meta[property='og:image']", "content"),
            ],
            None,
        )?;
        if excluded(&info.title) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        Self::details(path, body)?;
        let slug = path.trim_end_matches('/');
        let season = slug
            .strip_suffix("-sezon")
            .and_then(|s| s.rsplit_once('-'))
            .and_then(|v| number(v.1));
        let suffix = if path.ends_with('/') { "d" } else { "p" };
        let mut out = BTreeMap::<u32, Episode>::new();
        let selector = format!("[data-ep-items] a.ep-item__link[href]{PASSIVE}");
        for row in rows(
            body,
            &selector,
            &[("", "href"), (".ep-item__title", "")],
            512,
        )? {
            let Some(link) = field(&row, 0).and_then(web::path::<Self>) else {
                continue;
            };
            let Some((parent, n)) = part(link) else {
                continue;
            };
            if parent != slug || field(&row, 1).is_some_and(excluded) {
                continue;
            }
            let title = field(&row, 1)
                .and_then(name)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Bölüm {n}"));
            let choice = Episode {
                target: format!("{suffix}/{link}"),
                number: Some(n),
                title,
                season: season.map(|s| (s, format!("{s}. Sezon"))),
            };
            if let Some(prior) = out.get(&n) {
                if prior.target == choice.target && prior.title == choice.title {
                    continue;
                }

                return Err(Failure::Stale);
            }
            out.insert(n, choice);
        }
        Ok(out.into_values().collect())
    }

    fn playable(key: &str) -> bool {
        target(key).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, key: &str) -> Result<Page> {
        if edition.work_kind != "anime" {
            return Err(Failure::Permission);
        }
        let (path, show) = target(key).ok_or(Failure::Permission)?;
        let detail = web::fetch::<Self>(&format!("{}/{show}", Self::BASE))?;
        if !Self::episodes(&show, &detail)?
            .iter()
            .any(|item| item.target == key)
        {
            return Err(Failure::Stale);
        }
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let (series, ep) = part(path).ok_or(Failure::Stale)?;
        let season = series
            .strip_suffix("-sezon")
            .and_then(|p| p.rsplit_once('-'))
            .and_then(|(_, s)| number(s));
        omnira_regional_video::episode::merge(
            (season, Some(ep)),
            omnira_regional_video::players::page_scope(&body)?,
        )
        .ok_or(Failure::Stale)?;
        let records = rows(
            &body,
            "script#epspage-data[type='application/json']",
            &[("", "")],
            2,
        )?;
        let [record] = records.as_slice() else {
            return Err(Failure::Unavailable);
        };
        let raw = field(record, 0)
            .filter(|v| v.len() <= 65536)
            .ok_or(Failure::Unavailable)?;
        let choices = servers(&parse(raw)?)?;
        routing::selected(req, edition, Self::NAME, choices.into_tracks())
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 5>);

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn exact_anime_players_without_redirect_fallbacks() {
        let data = json!({"fansubs":[{"players":[
            {"embed_url":"https://vidoza.net/embed-Example2.html","embeddable":false},
            {"embed_url":"https://unknown.invalid/a","original_url":"https://vidoza.net/embed-Example3.html"},
            {"original_url":"https://csst.online/embed/River099"}
        ]}]});
        let choices = servers(&data)
            .expect("eligible original anime player")
            .into_tracks();
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].label, "CSST");
        assert!(target("p/river/bolum-02").is_none());
        assert!(later_page("?page=9", 2));
        assert!(!later_page("/other?page=9", 2));
        assert!(!later_page(
            "https://animetr.co.evil.test/seriler?page=9",
            2
        ));
    }
}
