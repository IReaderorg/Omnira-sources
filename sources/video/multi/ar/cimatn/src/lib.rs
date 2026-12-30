// SPDX-License-Identifier: Apache-2.0
//! re-3arabi CimaTn, a8fbff3a. Only explicit posts and public players on
//! the declared site. No Blogger substitution or protected SmartPlayer.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
#[path = "../../../id/indomax/src/controls.rs"]
pub mod controls;
#[path = "../../tuniflix/src/coordinates.rs"]
mod coordinates;
#[path = "../../../id/indomax/src/player_reference.rs"]
pub mod reference;
mod seasons;

use coordinates::Selected;
use omnira_regional_video::{
    Guest, routing,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};

struct Registration;

fn excluded(label: &str) -> bool {
    arabic::blocked(label)
        || label
            .to_ascii_lowercase()
            .split(|ch: char| !ch.is_alphanumeric())
            .any(|part| {
                matches!(
                    part,
                    "premium" | "paywall" | "locked" | "trailer" | "ads" | "private"
                )
            })
}

fn post(raw: &str) -> Result<&str> {
    let path = arabic::route(raw)?;
    let stem = path.strip_suffix(".html").ok_or(Failure::Permission)?;
    let name = stem.rsplit('/').next().ok_or(Failure::Permission)?;
    let decoded = web::form_value(stem).ok_or(Failure::Permission)?;
    if name.is_empty()
        || excluded(&decoded)
        || decoded.split('/').any(|s| {
            matches!(
                s,
                "feeds"
                    | "search"
                    | "label"
                    | "login"
                    | "admin"
                    | "redirect"
                    | "proxy"
                    | "account"
                    | "api"
                    | "logout"
                    | "ads"
            )
        })
    {
        return Err(Failure::Permission);
    }
    Ok(name)
}

fn cards(url: &str) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    arabic::cards(
        &html,
        "#holder a.itempost[href]",
        &[
            ("", "href"),
            ("#item-name", ""),
            ("img", "src"),
            ("img", "data-src"),
            (".entry-label", ""),
        ],
        false,
    )
}

fn offers(page: &str, html: &str, edition: Edition<'_>) -> Result<Vec<Track>> {
    let mut tracks = Vec::new();
    // Only selected-post players. Never submit a protected internal
    // wrapper to a different service or visit a third-party frame.
    controls::collect(
        html,
        page,
        Registration::NAME,
        edition,
        ".SingleContent",
        &["src", "data-src"],
        &mut tracks,
    )?;
    if !tracks.iter().any(|t| t.kind == "video") {
        return Err(Failure::Unavailable);
    }
    Ok(tracks)
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.cimatn";
    const KEY: &'static str = "cimatn";
    const NAME: &'static str = "CimaTn";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://www.cimatn.com";
    const INFO: &'static str = "تصفح الأفلام والمسلسلات التونسية واختر حلقة ومشغلًا متاحًا.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "أحدث الإضافات"),
        ("movies", "أفلام تونسية"),
        ("series", "مسلسلات تونسية"),
        ("ramadan", "رمضان 2025"),
        ("drama", "دراما"),
        ("comedy", "كوميديا"),
        ("action", "أكشن"),
    ];

    fn list(id: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let (_, label) = Self::LISTS
            .iter()
            .find(|(key, _)| *key == id)
            .ok_or(Failure::Unsupported)?;
        let label = if id == "ramadan" {
            "رمضان2025"
        } else {
            *label
        };
        let url = web::query(&format!("{}/search", Self::BASE), "q", label)?;
        let (_, encoded) = url.split_once("?q=").ok_or(Failure::InvalidResponse)?;
        cards(&format!(
            "{}/search/label/{}",
            Self::BASE,
            encoded.replace('+', "%20")
        ))
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 || excluded(query) {
            return Ok(web::empty());
        }
        cards(&web::query(&format!("{}/search", Self::BASE), "q", query)?)
    }

    fn catalog_path(raw: &str) -> Result<&str> {
        post(raw)?;
        Ok(raw)
    }

    fn kind(path: &str) -> Result<&'static str> {
        if post(path)?.contains("film-") {
            Ok("movie")
        } else {
            Ok("series")
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let details = web::info::<Self>(
            path,
            body,
            &[
                ("h1.PostTitle", ""),
                (".StoryArea, .SingleContent", ""),
                ("#poster img", "src"),
            ],
            Some(".RightTaxContent a"),
        )?;
        if excluded(&details.title) || details.genres.iter().any(|s| excluded(s)) {
            return Err(Failure::Permission);
        }
        Ok(details)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, body)?;
        if Self::kind(path)? == "movie" {
            seasons::film(&info.title, body)?;
            offers(&info.key, body, Edition::movie())?;
            let mut films = arabic::film(path, &info.title)?;
            for film in &mut films {
                film.target = format!("film/{}", film.target);
                web::route(&film.target)?;
            }
            return Ok(films);
        }
        seasons::list(&info, body)
    }

    fn playable(path: &str) -> bool {
        arabic::expand(path).is_ok()
    }

    fn selection(req: &Request, edition: Edition<'_>, key: &str) -> Result<Page> {
        if req.extraction()?.1.is_some() {
            return Err(Failure::Permission);
        }
        let choice = Selected::from_key(key, edition.work_kind)?;
        let path = web::path::<Self>(&choice.url).ok_or(Failure::Permission)?;
        if Self::kind(path)? != edition.work_kind {
            return Err(Failure::Permission);
        }
        let body = web::fetch::<Self>(&choice.url)?;
        let details = Self::details(path, &body)?;
        choice.confirm(&details.title)?;
        if choice.episode.is_none() {
            seasons::film(&details.title, &body)?;
        } else {
            for row in web::rows(&body, ".allepcont .row a.active h2", &[("", "")], 2)? {
                if let Some(title) = web::field(&row, 0) {
                    choice.confirm(title)?;
                }
            }
        }
        routing::selected(
            req,
            edition,
            Self::NAME,
            offers(&choice.url, &body, edition)?,
        )
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
