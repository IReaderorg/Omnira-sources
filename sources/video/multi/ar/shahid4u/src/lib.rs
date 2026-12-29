// SPDX-License-Identifier: Apache-2.0
use omnira_cartoony_public as public;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
    templates::playback::Links,
};
use omnira_regional_video::arabic_anime;
use omnira_source_sdk::content::{Page, Request};

struct Shahid4u;

fn item(path: &str) -> Option<(&str, &str)> {
    public::catalog_path(path).ok()?;
    let entry = arabic_anime::target(path)?;
    matches!(entry.0,"movie" | "movies" | "film" | "tv" | "episode" | "episodes" | "season" | "series")
        .then_some(entry)
}

fn cards(url:&str, slider:bool, paged:bool) -> Result<BookPage> {
    let source = web::fetch::<Shahid4u>(url)?;
    let more = paged && !web::rows(
        &source, "ul.pagination li.page-item.active + li.page-item a", &[("", "href")],4,
    )?.is_empty();
    let selector = if slider {
        "div.glide li.glide__slide:not(.glide__slide--clone), div.shows-container.row div[class*='col-']"
    } else {
        "div.shows-container.row div[class*='col-']"
    };
    web::catalog::<Shahid4u>(&source,selector,&[
        ("a.show-card, a.show.card, a.glide_post, a", "href"),
        ("p.title, h3",""), ("img","data-src"), ("div.card-content",""),
        ("img","src"), ("img","alt"),
    ],more)
}

impl Web for Shahid4u {
    const ID: &'static str = "org.omnira.ar.shahid4u";
    const KEY: &'static str = "shahid4u";
    const NAME: &'static str = "Shahid4u";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://shaheid4u.name";
    const INFO: &'static str = "شاهد فور يو للأفلام والمسلسلات والحلقات مع اختيار رابط مباشر لكل حلقة.";
    const LISTS: &'static [(&'static str,&'static str)] = &[
        ("home","أبرز العروض"), ("movies","أفلام أجنبي"), ("arabic","أفلام عربي"),
        ("hindi","أفلام هندي"), ("animation","أفلام أنمي"), ("series","مسلسلات أجنبي"),
        ("arabic-series","مسلسلات عربي"), ("turkish","مسلسلات تركية"), ("anime","مسلسلات أنمي"),
    ];

    fn list(id:&str, n:u32) -> Result<BookPage> {
        let category = match id {
            "home" if n==1 => return cards(&format!("{}/",Self::BASE),true,false),
            "home" => return Ok(web::empty()),
            "movies" => "افلام-اجنبي",
            "arabic" => "افلام-عربي",
            "hindi" => "افلام-هندي",
            "animation" => "افلام-انمي",
            "series" => "مسلسلات-اجنبي",
            "arabic-series" => "مسلسلات-عربي",
            "turkish" => "مسلسلات-تركية",
            "anime" => "مسلسلات-انمي",
            _ => return Err(Failure::Unsupported),
        };
        let mut url = format!("{}/category/",Self::BASE);
        for byte in category.bytes() {
            if byte == b'-' {url.push('-');} else {url.push_str(&format!("%{byte:02X}"));}
        }
        cards(&format!("{url}?page={n}"),false,true)
    }

    fn search(q:&str,n:u32) -> Result<BookPage> {
        if n!=1 {return Ok(web::empty());}
        cards(&web::query(&format!("{}/search",Self::BASE),"s",q)?,false,false)
    }

    fn catalog_path(path:&str) -> Result<&str> {
        item(path).map(|_|path).ok_or(Failure::InvalidResponse)
    }

    fn kind(path:&str) -> Result<&'static str> {
        let (family,slug) = item(path).ok_or(Failure::InvalidResponse)?;
        let label = web::form_value(slug).ok_or(Failure::InvalidResponse)?;
        if label.split(['-','_']).any(|s|s.eq_ignore_ascii_case("anime") || matches!(s,"انمي"|"أنمي")) {
            return Ok("anime");
        }
        Ok(if matches!(family,"movie"|"movies"|"film") { "movie" } else { "series" })
    }

    fn details(path:&str,html:&str) -> Result<BookDetails> {
        web::info::<Self>(path, html, &[
            ("span.title, h1.title, h1, [itemprop='name']", ""),
            ("span.description, .description, .entry-content p, .story-content, div.story, .movie-story p, p.plot, .summary", ""),
            ("div.poster-side img, div.poster img, img[itemprop='image']","src"),
            ("meta[property='og:title'],meta[name='twitter:title']", "content"),
            ("meta[property='og:image'],meta[name='twitter:image']", "content"),
        ], None)
    }

    fn episodes(path:&str,html:&str) -> Result<Vec<Episode>> {
        let handle = public::target(path).ok_or(Failure::InvalidResponse)?;
        if Self::playable(&handle) {
            let title = Self::details(path,html)?.title;
            let number = web::ordinal(&title, &["الحلقة","حلقة","episode"]);
            return Ok(vec![public::episode::<Self>(path,&title,number).ok_or(Failure::Unavailable)?]);
        }
        let mut out = vec![];
        for row in web::rows(html,"div.w-100.bg-main.rounded.my-4 a.epss:not([href*='/season/'])",
            &[("", "href"), ("","")],1024)?
        {
            let (Some(href), Some(title))=(web::field(&row,0),web::field(&row,1)) else {continue};
            let Some(target) = web::path::<Self>(href) else {continue};
            if !matches!(item(target), Some(("episode"|"episodes",_))) {continue;}
            let number = web::ordinal(title,&["الحلقة","حلقة","episode"])
                .or_else(||web::ordinal(&format!("episode {title}"),&["episode"]));
            if let Some(ep) = public::episode::<Self>(target,title,number) {
                out.push(ep);
            }
        }
        out.sort_by_key(|ep|ep.number.unwrap_or(u32::MAX));
        Ok(out)
    }

    fn episode_page(req:&Request, body:&str) -> Result<Page> {
        arabic_anime::season_page::<Self>(req,body,"season")
    }

    fn playable(target:&str) -> bool {
        public::decode(target).is_some_and(|path| matches!(item(&path),Some(("movie"|"movies"|"film"|"episode"|"episodes",_))))
    }

    fn load(target:&str,links:&mut Links) -> Result<()> {
        let decoded = public::decode(target).filter(|_| Self::playable(target)).ok_or(Failure::Permission)?;
        let (_,slug) = decoded.split_once('/').ok_or(Failure::Permission)?;
        let page = format!("{}/watch/{slug}", Self::BASE);
        let document = web::fetch::<Self>(&page)?;
        if public::player::<Self>(&page, &document, links)? {return Ok(());}
        for row in web::rows(&document,
            "iframe[src], li[data-link], .servers-list [data-url], .server-list [data-url], a.watch-server[href]",
            &[("","src"),("","data-link"),("","data-url"),("","href"),("","data-quality"),
              ("","data-drm"),("","data-headers"),("","data-encrypted"),("","data-license"),("","hidden")],
            64)?
        {
            if row[5..].iter().any(Option::is_some) {continue;}
            let Some(file)=(0..4).find_map(|n|web::field(&row,n)) else {continue};
            public::add::<Self>(links,file,web::field(&row,4))?;
        }
        Ok(())
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Shahid4u>>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_watch_selection_cannot_request_download_or_account_pages() {
        assert_eq!(Shahid4u::kind("series/river-anime"),Ok("anime"));
        assert!(Shahid4u::playable("episode/river-2"));
        for path in ["download/river","account/river","watch/river","season/river","movie/a/other"] {
            assert!(!Shahid4u::playable(path));
        }
    }
}
