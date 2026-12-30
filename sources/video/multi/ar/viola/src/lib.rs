// SPDX-License-Identifier: Apache-2.0
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
mod players;
#[path = "../../egydead/src/sites.rs"]
pub mod sites;
mod watch;

use omnira_regional_video::{
    Guest,
    web::{self, Episode, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};

struct Registration;
const LAYOUT: watch::Layout = watch::Layout::Viola;

const GRID: &str = "a[href*='watch.php?vid=']";
const SECTIONS: &[(&str, &str)] = &[
    ("home", "index.php"),
    ("movies", "movies.php"),
    ("series", "all-series.php"),
    ("latest", "episodes.php"),
    ("popular", "topvideos.php"),
    ("world", "category.php?cat=aflam"),
    ("arabic", "category.php?cat=aflamarabic"),
    ("shows", "category.php?cat=moslslatarabic"),
    ("anime", "category.php?cat=animemotrjm"),
];

impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.viola";
    const KEY: &'static str = "viola";
    const NAME: &'static str = "Vio-La";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://hq.vio-la.com";
    const INFO: &'static str = "أفلام ومسلسلات مع اختيار الموسم والحلقة والخادم العام.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("home", "الرئيسية"),
        ("movies", "أفلام"),
        ("series", "مسلسلات"),
        ("latest", "أحدث الحلقات"),
        ("popular", "الأكثر مشاهدة"),
        ("world", "أفلام أجنبية"),
        ("arabic", "أفلام عربية"),
        ("shows", "مسلسلات عربية"),
        ("anime", "أنمي مترجم"),
    ];

    fn list(id: &str, n: u32) -> Result<BookPage> {
        let (_, route) = SECTIONS
            .iter()
            .find(|(name, _)| *name == id)
            .ok_or(Failure::Unsupported)?;
        let mut url = format!("{}/{route}", Self::BASE);
        if n > 1 {
            url = web::query(&url, "page", &n.to_string())?;
        }
        watch::cards(&web::fetch::<Self>(&url)?, GRID, true, None)
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 || q.trim().is_empty() || arabic::blocked(q) {
            return Ok(web::empty());
        }
        let mut url = web::query(&format!("{}/search.php", Self::BASE), "keywords", q.trim())?;
        url.push_str("&video-id=");
        watch::cards(&web::fetch::<Self>(&url)?, GRID, false, None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        Ok(watch::work(path)?.0)
    }
    fn details(path: &str, body: &str) -> Result<BookDetails> {
        watch::info(path, body)
    }
    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        watch::entries(path, body)
    }
    fn playable(handle: &str) -> bool {
        watch::playable(handle)
    }
    fn selection(req: &Request, edition: Edition<'_>, handle: &str) -> Result<Page> {
        watch::open(req, edition, handle)
    }
}

omnira_source_sdk::export_extended_source!(Guest<watch::Catalog, 2>);
