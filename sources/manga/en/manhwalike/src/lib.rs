// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/manhwalike at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.manhwalike";
const NAME: &str = "Manhwalike";
const LANG: &str = "en";
const SITE: &str = "https://manhwato.com";
const BASE: &str = "https://manhwato.com";
const SLUG: &str = "manhwalike";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Manhwalike · en · manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/top-manga?page={n}",".mt-updates article.mt-update",".mt-update__title a",".mt-update__title a",".mt-update__cover img@src",".mt-pager a[rel=next]"],
    ["/?page={n}",".mt-updates article.mt-update",".mt-update__title a",".mt-update__title a",".mt-update__cover img@src",".mt-pager a[rel=next]"],
    ["/search?q={q}&page={n}",".mt-updates article.mt-update",".mt-update__title a",".mt-update__title a",".mt-update__cover img@src",".mt-pager a[rel=next]"],
];
const INFO: [&str; 6] = ["h1.mt-dhero__title","figure.mt-dhero__cover img@src","p.mt-dhero__by",".mt-synopsis .about",".mt-dhero__tags .mt-kind--ongoing, .mt-dhero__tags .mt-kind--end","ul.mt-dhero__genres a"];
const INDEX: [&str; 4] = ["ol.mt-clist li a",".",".mt-clist__name","time@datetime"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = ".mt-pages figure.mt-page img, .mt-pages .page-chapter img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
