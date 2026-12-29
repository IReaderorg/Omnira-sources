// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangayi at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangayi";
const NAME: &str = "MangaYi";
const LANG: &str = "en";
const SITE: &str = "https://mangayi.com";
const BASE: &str = "https://mangayi.com";
const SLUG: &str = "mangayi";
const ORIGINS: &[&str] = &[SITE, "https://scp.keterfoundation.com"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaYi · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/api/search","","","","",""],
    ["/api/search","","","","",""],
    ["/api/search","","","","",""],
];
const INFO: [&str; 6] = ["h1.m-title",".cover-wrap img.cover-image@src",".m-authors",".m-summary p","",".m-genres .pill"];
const INDEX: [&str; 4] = ["div.chapters-list a.c:not(.unreleased)",".",".t",".chapter-d"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "div.c-images img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
