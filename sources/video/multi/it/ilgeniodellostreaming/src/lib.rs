// SPDX-License-Identifier: GPL-3.0-or-later
//! DieGon, ItaliaInStreaming v2. See NOTICE for the reference and restrictions.
pub mod mirrors;
use omnira_regional_video::{
    Guest, players,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    host::http,
    protocol::{BookDetails, BookPage, HostHttpRequest},
    simple::encode_query_component,
    templates::media::Edition,
};
use std::collections::BTreeSet;

struct Genio;
type Package = Guest<Hosted<Genio>>;
omnira_source_sdk::export_extended_source!(Package);

fn public(text: &str) -> bool {
    players::public_hint(text)
        && !text
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| {
                matches!(
                    word,
                    "erotico" | "erotici" | "adult" | "xxx" | "vietato" | "riservato" | "abbonati"
                )
            })
}

fn catalog(body: &str, grid: &str) -> Result<BookPage> {
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    for row in rows(
        body,
        grid,
        &[
            ("a", "href"),
            ("h3 a, .title a", ""),
            ("img", "alt"),
            ("img", "src"),
            ("img", "data-src"),
            (".se_num", ""),
            ("h3 a[href], .title a[href]", "href"),
            ("", "hidden"),
            ("", "data-premium"),
            ("", "data-locked"),
            ("", "data-private"),
        ],
        512,
    )? {
        if row[7..].iter().any(Option::is_some) {
            continue;
        }
        let Some(href) = field(&row, 6).or_else(|| field(&row, 0)) else {
            continue;
        };
        if field(&row, 5).is_some() && !href.contains("/serie-tv/") {
            continue;
        }
        let Some(title) = field(&row, 1)
            .or_else(|| field(&row, 2))
            .filter(|t| public(t))
        else {
            continue;
        };
        if let Some(book) =
            web::item::<Genio>(href, title, field(&row, 3).or_else(|| field(&row, 4)))
            && seen.insert(book.key.clone())
        {
            page.books.push(book);
        }
    }
    Ok(page)
}

fn search_form(term: &str) -> Result<String> {
    let url = format!("{}/index.php?do=search", Genio::BASE);
    let form = format!(
        "do=search&subaction=search&story={}",
        encode_query_component(term)
    );
    let mut req = HostHttpRequest::post(&url, form);
    req.use_cookies = false;
    req.allow_redirects = false;
    req.headers.insert(
        "Content-Type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    let response = http::request(&req).map_err(|e| match e.as_str() {
        "source.permission" => Failure::Permission,
        "source.authentication" => Failure::Authentication,
        "source.verification" => Failure::Verification,
        "source.rate_limited" => Failure::RateLimited,
        "source.region" => Failure::Region,
        _ => Failure::Network,
    })?;
    if response.final_url != url {
        return Err(Failure::Permission);
    }
    if response
        .headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge"))
        || response.body.contains("<title>Just a moment...</title>")
        || response
            .body
            .contains("challenges.cloudflare.com/turnstile")
    {
        return Err(Failure::Verification);
    }
    match response.status {
        200 if (1..=2_097_152).contains(&response.body.len()) => Ok(response.body),
        200 => Err(Failure::InvalidResponse),
        401 => Err(Failure::Authentication),
        402 => Err(Failure::Subscription),
        300..=399 | 403 => Err(Failure::Permission),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        451 => Err(Failure::Region),
        _ => Err(Failure::Unavailable),
    }
}

fn verify(path: &str, body: &str) -> Result<()> {
    let series = Genio::kind(path)? == "series";
    if rows(body, "link[rel='canonical']", &[("", "href")], 2)?
        .iter()
        .any(|r| field(r, 0).and_then(web::path::<Genio>) != Some(path))
        || !series && !rows(body, "#tv_tabs, .tt_season", &[("", "id")], 2)?.is_empty()
    {
        return Err(Failure::Stale);
    }
    for row in rows(body, "h1, .sgeneros a, .generos a", &[("", "")], 128)? {
        if field(&row, 0).is_some_and(|t| !public(t)) {
            return Err(Failure::Permission);
        }
    }
    Ok(())
}

impl Web for Genio {
    const ID: &'static str = "org.omnira.it.ilgeniodellostreaming";
    const KEY: &'static str = "ilgeniodellostreaming";
    const NAME: &'static str = "IlGenioDelloStreaming";
    const LANG: &'static str = "it";
    const BASE: &'static str = "https://il-geniodellostreaming.pics";
    const INFO: &'static str = "Film e serie con collegamenti pubblici selezionati per episodio.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("home", "Home"),
        ("film", "Archivio Film"),
        ("serie-tv", "Serie TV"),
        ("animazione", "Animazione"),
        ("avventura", "Avventura"),
        ("azione", "Azione"),
        ("commedia", "Commedia"),
        ("crime", "Crime"),
        ("documentario", "Documentario"),
        ("drammatico", "Drammatico"),
        ("famiglia", "Famiglia"),
        ("fantascienza", "Fantascienza"),
        ("fantasy", "Fantasy"),
        ("giallo", "Giallo"),
        ("guerra", "Guerra"),
        ("horror", "Horror"),
        ("musical", "Musical"),
        ("poliziesco", "Poliziesco"),
        ("romantico", "Romantico"),
        ("sportivo", "Sportivo"),
        ("storico-streaming", "Storico"),
        ("thriller", "Thriller"),
        ("western", "Western"),
        ("prossimamente", "Prossimamente"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        if page == 0 || !Self::LISTS.iter().any(|(key, _)| *key == section) {
            return Err(Failure::Unsupported);
        }
        let root = if section == "home" {
            format!("{}/", Self::BASE)
        } else {
            format!("{}/{section}/", Self::BASE)
        };
        let url = if page == 1 {
            root.clone()
        } else {
            format!("{root}page/{page}/")
        };
        let html = web::fetch::<Self>(&url)?;
        let mut result = catalog(
            &html,
            "#dt-insala .item, .items .item, #slider-movies-tvshows .item",
        )?;
        let next = format!("{root}page/{}/", page.saturating_add(1));
        let local = next
            .strip_prefix(Self::BASE)
            .ok_or(Failure::InvalidResponse)?;
        result.has_next_page = rows(&html, "a[href*='/page/']", &[("", "href")], 128)?
            .iter()
            .filter_map(|row| field(row, 0))
            .any(|href| href == next || href == local);
        Ok(result)
    }
    fn search(term: &str, page: u32) -> Result<BookPage> {
        if page != 1 || !public(term) {
            return Ok(web::empty());
        }
        catalog(&search_form(term)?, "#dle-content .item, .items .item")
    }
    fn kind(path: &str) -> Result<&'static str> {
        web::route(path)?;
        let (section, slug) = path.split_once('/').ok_or(Failure::Permission)?;
        let slug = slug.strip_suffix('/').unwrap_or(slug);
        if slug.is_empty() || slug.contains('/') || !public(slug) || slug.len() > 120 {
            return Err(Failure::Permission);
        }
        match section {
            "film" => Ok("movie"),
            "serie-tv" => Ok("series"),
            _ => Err(Failure::Permission),
        }
    }
    fn details(path: &str, body: &str) -> Result<BookDetails> {
        verify(path, body)?;
        let mut book = web::info::<Self>(
            path,
            body,
            &[("h1", ""), (".wp-content p", ""), (".poster img", "src")],
            Some(".sgeneros a, .generos a"),
        )?;
        if book.description.is_none() {
            let meta = rows(body, "[itemprop=description]", &[("", "content")], 8)?;
            book.description = meta
                .iter()
                .find_map(|row| field(row, 0))
                .filter(|s| s.len() <= 8192 && !s.contains(char::is_control))
                .map(str::to_owned);
        }
        Ok(book)
    }
    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        verify(path, body)?;
        Ok(mirrors::entries(path, body)?
            .into_iter()
            .filter(|(_, tracks)| !tracks.is_empty())
            .map(|(entry, _)| entry)
            .collect())
    }
    fn playable(handle: &str) -> bool {
        mirrors::work(handle).is_some()
    }
    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        let path = mirrors::work(target).ok_or(Failure::Permission)?;
        if Self::kind(path)? != edition.work_kind {
            return Err(Failure::Permission);
        }
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        verify(path, &body)?;
        let (_, tracks) = mirrors::entries(path, &body)?
            .into_iter()
            .find(|(row, _)| row.target == target)
            .ok_or(Failure::Stale)?;
        omnira_regional_video::routing::selected(req, edition, Self::NAME, tracks)
    }
}
