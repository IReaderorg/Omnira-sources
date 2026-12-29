// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/hentai18 at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.hentai18";
const NAME: &str = "Hentai18";
const LANG: &str = "en";
const SITE: &str = "https://hentai18.net";
const BASE: &str = "https://hentai18.net";
const SLUG: &str = "hentai18";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hentai18 · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/top-hentai{pagequery}","#comics-grid article.hx-card","h3.hx-card-title a","h3.hx-card-title a","img@src","a[rel=next]"],
    ["/new-manga-hentai{pagequery}","#comics-grid article.hx-card","h3.hx-card-title a","h3.hx-card-title a","img@src","a[rel=next]"],
    ["/search?s={q}{page}","#comics-grid article.hx-card","h3.hx-card-title a","h3.hx-card-title a","img@src","a[rel=next]"],
];
const INFO: [&str; 6] = [".hx-detail-info h1",".hx-detail-poster img@src","a.hx-pill-artist",".hx-synopsis-text",".hx-pill-status, .hx-pill-done",".hx-genres a.hx-genre"];
const INDEX: [&str; 4] = ["#chapter-list a.hx-ep",".",".hx-ep-name","time.hx-ep-date@datetime"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = ".hx-pages img[data-page]";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
