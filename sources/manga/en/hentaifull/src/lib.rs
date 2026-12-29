// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/hentaifull at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.hentaifull";
const NAME: &str = "HentaiFull";
const LANG: &str = "en";
const SITE: &str = "https://hentaifull.net";
const BASE: &str = "https://hentaifull.net";
const SLUG: &str = "hentaifull";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiFull · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/",".ep-sidebar .list-sidebar li",".tit a",".tit a","img@data-original",""],
    ["/?page={n}",".main-content .list_wrap li:has(.hentai-cover)",".title a",".title a","img@data-original",".pagination li.active + li"],
    ["/{q}.html?page={n}",".main-content .list_wrap li:has(.hentai-cover)",".title a",".title a","img@data-original",".pagination li.active + li"],
];
const INFO: [&str; 6] = [".main-head h1",".comic-thumb-detail img@src","",".hentai-info .desc","",""];
const INDEX: [&str; 4] = ["#chapter-list .citem","a","a",".time"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = ".chapter-content .item-photo img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
