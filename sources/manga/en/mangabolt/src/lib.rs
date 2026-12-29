// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangabolt at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangabolt";
const NAME: &str = "MangaBolt";
const LANG: &str = "en";
const SITE: &str = "https://mangabolt.com";
const BASE: &str = "https://mangabolt.com";
const SLUG: &str = "mangabolt";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaBolt · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/search?page={n}","article.series-card","h3 a","h3 a",".cover-link img@src",".pagination a[rel=next]"],
    ["/search?sort=updated&page={n}","article.series-card","h3 a","h3 a",".cover-link img@src",".pagination a[rel=next]"],
    ["/search?q={q}&page={n}","article.series-card","h3 a","h3 a",".cover-link img@src",".pagination a[rel=next]"],
];
const INFO: [&str; 6] = ["section.series-overview h1",".series-cover img@src","",".series-description","",".genre-list a"];
const INDEX: [&str; 4] = ["ol[data-full-chapters] li[data-chapter-entry] > a",".",".chapter-row-copy","time@datetime"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "[data-reader-stage] [data-page-slot] img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
