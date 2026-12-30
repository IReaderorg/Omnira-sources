// SPDX-License-Identifier: Apache-2.0
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
#[path = "../../viola/src/players.rs"]
mod players;
#[path = "../../egydead/src/sites.rs"]
pub mod sites;
#[path = "../../viola/src/watch.rs"]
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
const LAYOUT: watch::Layout = watch::Layout::Shahid;

const ALL: &str = "ul.pm-ul-browse-videos li,div.row.pm-featured-cat-row li";

impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.shahidwbas";
    const KEY: &'static str = "shahidwbas";
    const NAME: &'static str = "ShahidWBas";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://w30.shahidwbas.tv";
    const INFO: &'static str =
        "ابحث في عناوين الصفحة الرئيسية واختر حلقة من المواسم المتاحة وخادمًا عامًا.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] =
        &[("latest", "جديد الموقع"), ("featured", "أقسام مختارة")];

    fn list(id: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let selector = match id {
            "latest" => "ul.pm-ul-browse-videos li",
            "featured" => "div.row.pm-featured-cat-row li",
            _ => return Err(Failure::Unsupported),
        };
        let html = web::fetch::<Self>(&format!("{}/index.php", Self::BASE))?;
        watch::cards(&html, selector, false, None)
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 || q.trim().is_empty() || arabic::blocked(q) {
            return Ok(web::empty());
        }
        // Upstream search is an AJAX form with browser-only headers.
        // Keep this explicit home-page filter private from that endpoint.
        let body = web::fetch::<Self>(&format!("{}/index.php", Self::BASE))?;
        watch::cards(&body, ALL, false, Some(q.trim()))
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

omnira_source_sdk::export_extended_source!(Guest<watch::Catalog, 3>);
