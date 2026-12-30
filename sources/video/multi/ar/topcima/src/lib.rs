// SPDX-License-Identifier: Apache-2.0
use omnira_cartoony_public as public;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use omnira_regional_video::arabic_anime;
use omnira_source_sdk::content::{Page, Request};

#[path = "../../egibest/src/choices.rs"]
pub mod choices;
use choices::Choices;

struct Topcima;

fn route(raw: &str) -> Option<(&str, &str)> {
    public::catalog_path(raw).ok()?;
    let pair = arabic_anime::target(raw)?;
    matches!(pair.0, "movie" | "film" | "series" | "season" | "episode" | "anime" | "cartoon")
        .then_some(pair)
}

fn cards(url: &str, selector: &str) -> Result<BookPage> {
    let html = web::fetch::<Topcima>(url)?;
    web::catalog::<Topcima>(&html, selector, &[
        ("a", "href"), ("a", "title"), ("a img","data-src"),
        ("a h2, a h3, a .title, a .name",""), ("a img","src"),
    ], false)
}

fn episode_rows(path: &str, body: &str) -> Result<Vec<Episode>> {
    let (kind, id) = route(path).ok_or(Failure::InvalidResponse)?;
    if matches!(kind,"movie" | "film" | "episode") {
        let title = Topcima::details(path, body)?.title;
        let number = (kind == "episode").then(|| web::ordinal(&title, &["الحلقة","episode"])).flatten();
        return Ok(vec![public::episode::<Topcima>(path, &title, number).ok_or(Failure::Unavailable)?]);
    }
    let mut entries = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let season = if kind == "season" {
        web::form_value(id).and_then(|s|web::ordinal(&s,&["الموسم","season"]))
    } else {
        None
    };
    for row in web::rows(body, ".allepcont .row > a",
        &[("", "href"), ("h2",""), (".epnum",""), ("","title")], 1024)?
    {
        let Some(target) = web::field(&row,0).and_then(web::path::<Topcima>) else {continue};
        if !matches!(route(target),Some(("episode",_))) || !seen.insert(target.to_owned()) {
            continue;
        }
        let Some(title) = [1,3,2].into_iter().find_map(|n|web::field(&row,n)) else {continue};
        let number = web::field(&row,2)
            .and_then(|s|web::ordinal(s,&["الحلقة","episode"]).or_else(||s.parse().ok()))
            .or_else(||web::ordinal(title,&["الحلقة","episode"]));
        let mut ep = public::episode::<Topcima>(target,title,number).ok_or(Failure::InvalidResponse)?;
        ep.season = season.filter(|s| *s>0).map(|s|(s,format!("الموسم {s}")));
        entries.push(ep);
    }
    if entries.iter().all(|ep|ep.number.is_some()) {
        entries.sort_by_key(|ep|ep.number);
    } else {
        entries.reverse();
    }
    Ok(entries)
}

impl Web for Topcima {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.topcima";
    const KEY: &'static str = "topcima";
    const NAME: &'static str = "Topcima";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://web.topcinema.io";
    const INFO: &'static str = "الأفلام والمسلسلات والأنمي بحسب المواسم والحلقات المتاحة على صفحات الموقع.";
    const LISTS: &'static [(&'static str, &'static str)] = &[("home", "الرئيسية")];

    fn list(id: &str, n:u32) -> Result<BookPage> {
        if id != "home" { return Err(Failure::Unsupported); }
        if n != 1 { return Ok(web::empty()); }
        cards(&format!("{}/",Self::BASE), ".Slides--Main .Slides--Item, section.Two--Items .Posts--List .Small--Box")
    }

    fn search(q:&str, n:u32) -> Result<BookPage> {
        if n != 1 { return Ok(web::empty()); }
        let url = web::query(&format!("{}/search/",Self::BASE),"query",q)?;
        cards(&format!("{url}&type=all"), ".Posts--List .Small--Box")
    }

    fn catalog_path(raw: &str) -> Result<&str> {
        route(raw).map(|_|raw).ok_or(Failure::InvalidResponse)
    }

    fn kind(path:&str) -> Result<&'static str> {
        match route(path) {
            Some(("movie" | "film",_)) => Ok("movie"),
            Some(("series" | "season" | "episode",_)) => Ok("series"),
            Some(("anime" | "cartoon",_)) => Ok("anime"),
            _ => Err(Failure::InvalidResponse),
        }
    }

    fn details(path:&str, body:&str) -> Result<BookDetails> {
        web::info::<Self>(path, body, &[
            ("h1.post-title a, h1.post-title",""), (".story p",""),
            (".MainSingle .left .image img","data-src"), ("meta[property='og:title']","content"),
            ("meta[property='og:image']","content"),
        ],None)
    }

    fn episodes(path:&str, body:&str) -> Result<Vec<Episode>> {
        episode_rows(path,body)
    }

    fn episode_page(req:&Request, html:&str) -> Result<Page> {
        // Season traversal stays in the existing bounded group owner. It
        // compares show slugs, handles continuation and rejects stale pages.
        arabic_anime::season_page::<Self>(req,html,"season")
    }

    fn playable(target:&str) -> bool {
        public::decode(target).is_some_and(|path|matches!(route(&path),Some(("movie"|"film"|"episode",_))))
    }

    fn selection(req: &Request, edition: Edition<'_>, handle: &str) -> Result<Page> {
        let path = public::decode(handle).filter(|_|Self::playable(handle)).ok_or(Failure::Permission)?;
        if req.extraction()?.1.is_some() || (edition.work_kind == "movie") != (Self::kind(&path)? == "movie") {
            return Err(Failure::Permission);
        }
        let mut options = Choices::default();
        let page = format!("{}/{}/watch/",Self::BASE,path.trim_end_matches('/'));
        let body = web::fetch::<Self>(&page)?;
        public::player::<Self>(&page, &body, &mut options.direct)?;
        // Public inline options only. A third-party frame remains a frame.
        for row in web::rows(&body, &choices::controls("iframe[src], [data-link], [data-embed], [data-src]:not(video):not(source):not(track):not(img), [data-url]"), &[
            ("","src"), ("","data-link"), ("","data-embed"), ("","data-src"), ("","data-url"),
            ("","data-quality"), ("","title"), ("","data-drm"), ("","data-license"),
            ("","data-encrypted"), ("","data-headers"), ("","class"), ("","data-preview"), ("","hidden"),
        ],128)? {
            if row[7..=10].iter().chain(&row[12..]).any(Option::is_some)
                || web::field(&row,11).is_some_and(|s|s.split_whitespace().any(|k| matches!(k,"ad"|"trailer"|"preview")))
            {
                continue;
            }
            let label = web::field(&row,5).or_else(||web::field(&row,6));
            for url in (0..5).filter_map(|i|web::field(&row,i)) {
                if !options.registered(url, label) {
                    public::add::<Self>(&mut options.direct, url, label)?;
                }
            }
        }
        options.selected::<Self>(req, edition)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Topcima>, 2>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_series_or_download_route_can_be_played() {
        assert!(Topcima::playable("episode/river-2/"));
        assert!(Topcima::playable("movie/river/"));
        for path in ["series/river", "episode/river-2/watch", "episode/river-2/download/", "movie/a%2Fb", "season/river-1"] {
            assert!(!Topcima::playable(path));
        }
    }
}
