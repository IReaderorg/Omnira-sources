// SPDX-License-Identifier: Apache-2.0
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
#[path = "../../tuniflix/src/coordinates.rs"]
mod coordinates;
mod grid;
mod player;
#[path = "../../egydead/src/sites.rs"]
pub mod sites;
mod tabs;

use grid::Layout;
use omnira_regional_video::{
    Guest,
    web::{Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};

struct Registration;

const SITE: Layout = Layout::CimaLight;
const ROUTES: &[(&str, &str)] = &[
    ("home", "main16"),
    ("films", "movies.php"),
    ("latest", "episodes.php"),
    ("series", "all-series.php"),
];

impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.cimalight";
    const KEY: &'static str = "cimalight";
    const NAME: &'static str = "CimaLight";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://r.cimalight.co";
    const INFO: &'static str = "اكتشف الأفلام والمسلسلات، واختر حلقة وخادمًا عامًا معتمدًا.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("home", "الرئيسية"),
        ("films", "أفلام"),
        ("latest", "أحدث الحلقات"),
        ("series", "أحدث المسلسلات"),
    ];

    fn list(id: &str, n: u32) -> Result<BookPage> {
        SITE.list(ROUTES, id, n)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        SITE.search(q, n)
    }
    fn catalog_path(path: &str) -> Result<&str> {
        arabic::route(path)
    }
    fn kind(path: &str) -> Result<&'static str> {
        grid::kind(path)
    }
    fn details(path: &str, body: &str) -> Result<BookDetails> {
        SITE.details(path, body)
    }
    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        SITE.episodes(path, body)
    }
    fn playable(path: &str) -> bool {
        arabic::expand(path).is_ok()
    }
    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        player::open(SITE, req, edition, target)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 3>);
