// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/hentaiyoga at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.hentaiyoga";
const NAME: &str = "Hentai.yoga";
const LANG: &str = "en";
const SITE: &str = "https://hentai.yoga";
const BASE: &str = "https://hentai.yoga";
const SLUG: &str = "hentaiyoga";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hentai.yoga · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/manga?page={n}","section.gallery-grid-section article.mcard","a.mcard-title-link",".mcard-title","img@src","a[rel=next]"],
    ["/manga?page={n}","section.gallery-grid-section article.mcard","a.mcard-title-link",".mcard-title","img@src","a[rel=next]"],
    ["/manga?s={q}&page={n}","section.gallery-grid-section article.mcard","a.mcard-title-link",".mcard-title","img@src","a[rel=next]"],
];
const INFO: [&str; 6] = [".manga-title-section h1",".manga-thumbnail-large img@src","",".manga-description","","dl.manhwa-info dd.manhwa-genres a"];
const INDEX: [&str; 4] = ["ul.manga-chapters-list a.manga-chapter-list-link",".",".manga-chapter-list-title",".manga-chapter-list-meta"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "img.chapter-image";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
