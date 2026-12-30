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


// Shahid4u.loadLinks exposes both visible controls and a static array of
// players. Accept one literal declaration, never an expression or hidden
// relay. A record containing any unknown directive is not a public file.
fn advertised(row: &serde_json::Value) -> Option<(&str, Option<&str>)> {
    let object = row.as_object()?;
    if !object.keys().all(|k| matches!(k.as_str(), "name" | "rank" | "url" | "src")) {
        return None;
    }
    if let Some(rank) = object.get("rank") {
        let n = rank.as_u64().or_else(|| rank.as_str()?.parse::<u64>().ok())?;
        if n >= 900_000 {
            return None;
        }
    }
    let name = match object.get("name") {
        Some(value) => Some(value.as_str()?.trim()),
        None => None,
    };
    let main = object.get("url").and_then(|v|v.as_str()).filter(|s|!s.is_empty());
    let alternate = object.get("src").and_then(|v|v.as_str()).filter(|s|!s.is_empty());
    if main.is_some() && alternate.is_some() && main != alternate {
        return None;
    }
    let url = main.or(alternate)?;
    eligible(url, name).then_some((url, name))
}

fn eligible(url: &str, name: Option<&str>) -> bool {
    if url.len() > 4096 || name.is_some_and(|label| label.len() > 96) {
        return false;
    }
    let label = name.unwrap_or_default().to_ascii_lowercase();
    let path = url.to_ascii_lowercase();
    !["backup", "mirror", "cdn player", "trailer", "preview", "advert"]
        .iter().any(|&tag| label.contains(tag))
        && !["/media/watch/", "/media/page/", "/media/api/"]
            .iter().any(|&tag| path.contains(tag))
}

fn static_servers(script: &str) -> Option<Vec<serde_json::Value>> {
    if script.len() > 32 * 1024 {
        return None;
    }
    let (head, tail) = script.trim().split_once('=')?;
    let mut words = head.split_ascii_whitespace();
    if !matches!(words.next()?, "const" | "var" | "let")
        || !matches!(words.next()?, "servers" | "player_servers" | "list_servers" | "hosts" | "watches")
        || words.next().is_some()
    {
        return None;
    }
    let tail = tail.trim_end();
    let rows: Vec<serde_json::Value> = serde_json::from_str(tail.strip_suffix(';').unwrap_or(tail)).ok()?;
    (rows.len() <= 64).then_some(rows)
}

fn listed_files(html: &str, options: &mut Choices) -> Result<()> {
    if !["servers", "hosts", "watches"].iter().any(|&label|html.contains(label)) {
        return Ok(());
    }
    let mut left = 64;
    for script in web::rows(html,
        "script:not([src]):not([type]),script:not([src])[type='text/javascript']",
        &[("", "")], 64)?
    {
        let Some(rows) = web::field(&script, 0).and_then(static_servers) else { continue };
        if rows.len() > left {
            return Err(Failure::InvalidResponse);
        }
        left -= rows.len();
        for row in &rows {
            if let Some((url, name)) = advertised(row)
                && !options.registered(url, name)
            {
                public::add::<Shahid4u>(&mut options.direct, url, name)?;
            }
        }
    }
    Ok(())
}

impl Web for Shahid4u {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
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

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        let decoded = public::decode(target).filter(|_| Self::playable(target)).ok_or(Failure::Permission)?;
        if req.extraction()?.1.is_some() || (edition.work_kind == "movie") != (Self::kind(&decoded)? == "movie") {
            return Err(Failure::Permission);
        }
        let mut options = Choices::default();
        let (_,slug) = decoded.split_once('/').ok_or(Failure::Permission)?;
        let page = format!("{}/watch/{slug}", Self::BASE);
        let document = web::fetch::<Self>(&page)?;
        public::player::<Self>(&page, &document, &mut options.direct)?;
        for row in web::rows(&document,
            &choices::controls("iframe[src], li[data-link], .servers-list [data-url], .server-list [data-url], a.watch-server[href], option[value]"),
            &[("","src"),("","data-link"),("","data-url"),("","href"),("","data-quality"),
              ("","data-drm"),("","data-headers"),("","data-encrypted"),("","data-license"),("","hidden"),
              ("","value"),("",""),("","disabled"),("","data-preview"),("","class")],
            64)?
        {
            if row[5..10].iter().chain(&row[12..14]).any(Option::is_some)
                || web::field(&row,14).is_some_and(|v|v.split_whitespace()
                    .any(|c|matches!(c,"ad"|"preview"|"trailer"))) { continue; }
            let label = web::field(&row,4).or_else(||web::field(&row,11));
            let Some(file) = [0, 1, 2, 3, 10].into_iter().find_map(|n|web::field(&row,n)) else {continue};
            if eligible(file, label) && !options.registered(file, label) {
                public::add::<Self>(&mut options.direct, file, label)?;
            }
        }
        listed_files(&document, &mut options)?;
        options.selected::<Self>(req, edition)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Shahid4u>, 3>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_public_server_choices_only() {
        let rows = static_servers(r#"const player_servers = [
            {"name":"720p","rank":1,"url":"https://video.example.org/a.mp4"},
            {"name":"Backup","url":"https://video.example.org/b.mp4"},
            {"rank":"900001","src":"https://video.example.org/c.mp4"},
            {"src":"https://video.example.org/media/watch/show.m3u8"},
            {"src":"https://video.example.org/e.mp4","drm":true},
            {"url":"https://video.example.org/e.mp4","src":"https://other.example.org/f.mp4"}
        ];"#).expect("literal");
        assert_eq!(rows.iter().filter_map(advertised).collect::<Vec<_>>(),
            vec![("https://video.example.org/a.mp4", Some("720p"))]);
        for sample in ["let servers = getPlayers()", "const servers = []; run()", "var suggestions = []"] {
            assert!(static_servers(sample).is_none());
        }
    }

    #[test]
    fn public_watch_selection_cannot_request_download_or_account_pages() {
        assert_eq!(Shahid4u::kind("series/river-anime"),Ok("anime"));
        assert!(Shahid4u::playable("episode/river-2"));
        for path in ["download/river","account/river","watch/river","season/river","movie/a/other"] {
            assert!(!Shahid4u::playable(path));
        }
    }
}
