// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/manhwa18dash at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.manhwa18dash";
const NAME: &str = "Manhwa18Dash";
const LANG: &str = "en";
const SITE: &str = "https://manhwa18dash.com";
const BASE: &str = "https://manhwa18dash.com";
const SLUG: &str = "manhwa18dash";
const ORIGINS: &[&str] = &[SITE, "https://cdn.manhwa18dash.com"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manhwa18Dash · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/data.json","","","","",""],
    ["/data.json","","","","",""],
    ["/data.json","","","","",""],
];
const INFO: [&str; 6] = ["#mangaTitle","#mangaCoverImg@src","#mangaAuthor","#mangaSynopsis","#mangaGenres span.tag","#mangaGenres a.tag"];
const INDEX: [&str; 4] = ["#chapter-list a.chapter-card","",".ch-num",".@data-added"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#pages-container img.manga-page";
const ATTRIBUTES: &[&str] = &["data-src","src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[
    ("sort", "Order", &[("popular", "popular"), ("latest", "latest"), ("newest", "newest")]),
    ("status", "Status", &[("ongoing", "ongoing"), ("completed", "completed")]),
];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
