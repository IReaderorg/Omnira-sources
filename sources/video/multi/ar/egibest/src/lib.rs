// SPDX-License-Identifier: Apache-2.0
use omnira_cartoony_public as public;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};

pub mod choices;
use choices::Choices;

struct EgyBest;

fn classification(path: &str) -> Option<&'static str> {
    public::catalog_path(path).ok()?;
    let decoded = web::form_value(path)?.to_ascii_lowercase();
    let mut words = decoded.trim_end_matches('/').split(['/', '-', '_']);
    let first = words.next()?;
    let kind = if first == "مشاهدة" {
        words.next()?
    } else {
        first
    };
    if words.next().is_none_or(str::is_empty) {
        return None;
    }
    match kind {
        "فيلم" | "film" | "movie" => Some("movie"),
        "مسلسل" | "حلقة" | "الحلقة" | "برنامج" | "series" | "episode" => {
            Some("series")
        }
        "انمي" | "أنمي" | "كرتون" | "anime" => Some("anime"),
        _ => None,
    }
}

fn title(value: &str) -> &str {
    ["فيلم", "مسلسل", "انمي", "أنمي", "كرتون", "برنامج"]
        .into_iter()
        .find_map(|kind| {
            value
                .strip_prefix("مشاهدة ")?
                .strip_prefix(kind)?
                .strip_prefix(' ')
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(value)
}

fn cards(url: &str, page: Option<u32>) -> Result<BookPage> {
    let html = web::fetch::<EgyBest>(url)?;
    let more = match page {
        Some(n) => !web::rows(
            &html,
            &format!("a[rel=next], a[href$='?page={}']", n + 1),
            &[("", "href")],
            16,
        )?
        .is_empty(),
        None => false,
    };
    let mut books = web::catalog::<EgyBest>(
        &html,
        "a.postBlockCol, a.postBlock",
        &[
            ("", "href"),
            ("h3.title, h3, span.title", ""),
            ("img", "src"),
            ("img", "alt"),
        ],
        more,
    )?;
    for item in &mut books.books {
        item.title = title(&item.title).to_owned();
    }
    Ok(books)
}

// Accept only the literal argument of one public server control. Do not
// execute handlers, parse JavaScript expressions or resolve nested players.
fn button(raw: &str) -> Option<&str> {
    let (name, args) = raw
        .trim()
        .trim_end_matches(';')
        .trim_end()
        .split_once('(')?;
    let args = args.trim().strip_suffix(')')?.trim();
    let args = match name.trim() {
        "loadIframe" => args
            .strip_prefix("this")?
            .trim_start()
            .strip_prefix(',')?
            .trim_start(),
        "window.open" => args,
        _ => return None,
    };
    let quote = args.chars().next().filter(|v| matches!(*v, '\'' | '"'))?;
    let (value, tail) = args[1..].split_once(quote)?;
    let tail = tail.trim();
    (tail.is_empty()
        || (name.trim() == "window.open"
            && tail
                .strip_prefix(',')
                .is_some_and(|s| matches!(s.trim(), "'_blank'" | "\"_blank\""))))
    .then_some(value)
}

fn playable_media(page: &str, body: &str) -> Result<Choices> {
    let mut options = Choices::default();
    // Explicit server buttons may offer another rendition beside the primary player.
    public::player::<EgyBest>(page, body, &mut options.direct)?;
    for row in web::rows(
        body,
        &choices::controls("li[onclick], a[onclick], button[onclick], iframe[src]"),
        &[
            ("", "onclick"),
            ("", "src"),
            ("", ""),
            ("", "data-drm"),
            ("", "data-license"),
            ("", "data-encrypted"),
            ("", "data-headers"),
            ("", "hidden"),
            ("", "class"),
        ],
        64,
    )? {
        if row[3..8].iter().any(Option::is_some)
            || web::field(&row, 8).is_some_and(|v| {
                v.split_whitespace()
                    .any(|c| matches!(c, "ad" | "trailer" | "preview"))
            })
        {
            continue;
        }
        let Some(url) = web::field(&row, 0)
            .and_then(button)
            .or_else(|| web::field(&row, 1))
        else {
            continue;
        };
        let label = web::field(&row, 2);
        if !options.registered(url, label) {
            public::add::<EgyBest>(&mut options.direct, url, label)?;
        }
    }
    Ok(options)
}

impl Web for EgyBest {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.egibest";
    const KEY: &'static str = "egibest";
    const NAME: &'static str = "EgyBest";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://egibest.org";
    const INFO: &'static str =
        "الأفلام والحلقات المنشورة في الصفحات العامة مع مراجعة روابط التشغيل المباشرة.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("trends", "التريند"),
        ("latest", "المضاف حديثاً"),
        ("movies", "أحدث الأفلام"),
        ("series", "أحدث الحلقات"),
        ("anime", "أحدث الكرتون"),
        ("ramadan", "مسلسلات رمضان"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let segment = match section {
            "trends" | "movies" | "series" => section,
            "latest" => "last",
            "anime" => "category/anime",
            "ramadan" => {
                "category/%D9%85%D8%B3%D9%84%D8%B3%D9%84%D8%A7%D8%AA-%D8%B1%D9%85%D8%B6%D8%A7%D9%86-2026"
            }
            _ => return Err(Failure::Unsupported),
        };
        cards(&format!("{}/{segment}/?page={n}", Self::BASE), Some(n))
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        cards(&web::query(&format!("{}/", Self::BASE), "s", q)?, None)
    }

    fn catalog_path(raw: &str) -> Result<&str> {
        public::catalog_path(raw)
    }

    fn kind(path: &str) -> Result<&'static str> {
        classification(path).ok_or(Failure::InvalidResponse)
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let mut book = web::info::<Self>(
            path,
            html,
            &[
                ("h1, .postTitle, .entry-title", ""),
                (".postDesc, .entry-content p, .storyLine", ""),
                ("meta[property='og:image']", "content"),
                ("meta[property='og:title']", "content"),
                ("img.postCoverImg, .postCover img, article img", "src"),
            ],
            Some("a[href*='/category/'], a[href*='/genre/']"),
        )?;
        book.title = title(&book.title).to_owned();
        Ok(book)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let mut episodes = Vec::new();
        let mut targets = std::collections::BTreeSet::new();
        if Self::kind(path)? != "movie" {
            let show = web::form_value(path).ok_or(Failure::InvalidResponse)?;
            let show = show.trim_end_matches('/').trim_start_matches("مشاهدة-");
            let show = show.split_once(['-', '/']).map_or(show, |(_, v)| v);
            let root = show.split("-الحلقة-").next().unwrap_or(show);
            for row in web::rows(
                body,
                "a.postBlock, div.postBlock a",
                &[("", "href"), ("", ""), ("", "title")],
                1024,
            )? {
                let Some(route) = web::field(&row, 0).and_then(web::path::<Self>) else {
                    continue;
                };
                let Some(name) = web::field(&row, 1).or_else(|| web::field(&row, 2)) else {
                    continue;
                };
                let Some(slug) = web::form_value(route) else {
                    continue;
                };
                let related = slug
                    .split(['-', '/'])
                    .collect::<Vec<_>>()
                    .windows(root.split(['-', '/']).count())
                    .any(|terms| terms.iter().copied().eq(root.split(['-', '/'])));
                let number = web::ordinal(name, &["الحلقة", "حلقة", "episode"])
                    .or_else(|| web::ordinal(&slug, &["الحلقة", "حلقة", "episode"]));
                if !related || number.is_none() || Self::kind(route) == Ok("movie") {
                    continue;
                }
                if let Some(mut entry) = public::episode::<Self>(route, name, number)
                    && targets.insert(entry.target.clone())
                {
                    entry.season = web::ordinal(name, &["الموسم", "season"])
                        .filter(|n| *n > 0)
                        .map(|n| (n, format!("الموسم {n}")));
                    episodes.push(entry);
                }
            }
        }
        if episodes.is_empty() {
            playable_media(&format!("{}/{path}", Self::BASE), body)?
                .available(Self::kind(path)?)?;
            let info = Self::details(path, body)?;
            episodes.push(
                public::episode::<Self>(path, &info.title, None).ok_or(Failure::Unavailable)?,
            );
        }
        episodes.sort_by_key(|e| (e.season.as_ref().map(|x| x.0), e.number));
        Ok(episodes)
    }

    fn playable(handle: &str) -> bool {
        public::decode(handle)
            .as_deref()
            .and_then(classification)
            .is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, handle: &str) -> Result<Page> {
        let route = public::decode(handle)
            .filter(|s| classification(s).is_some())
            .ok_or(Failure::Permission)?;
        if req.extraction()?.1.is_some()
            || (edition.work_kind == "movie") != (Self::kind(&route)? == "movie")
        {
            return Err(Failure::Permission);
        }
        let page = format!("{}/{route}", Self::BASE);
        playable_media(&page, &web::fetch::<Self>(&page)?)?.selected::<Self>(req, edition)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<EgyBest>, 2>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_player_arguments_only() {
        assert_eq!(
            button("loadIframe(this, 'https://media.example.org/a.mp4');"),
            Some("https://media.example.org/a.mp4")
        );
        assert_eq!(button("window.open('a','_blank')"), Some("a"));
        assert!(button("loadIframe(this, foo + 'other')").is_none());
        assert!(button("window.open('a'+x)").is_none());
        assert!(button("eval('a')").is_none());
    }

    #[test]
    fn arabic_catalog_keys_keep_the_service_kind() {
        assert_eq!(classification("مشاهدة-فيلم-النهر/"), Some("movie"));
        assert_eq!(classification("مسلسل-النهر-الحلقة-١"), Some("series"));
        assert!(classification("admin/movie").is_none());
    }
}
