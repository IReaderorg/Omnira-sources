// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangahere at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangahere";
const NAME: &str = "Mangahere";
const LANG: &str = "en";
const SITE: &str = "https://www.mangahere.cc";
const BASE: &str = "https://www.mangahere.cc";
const SLUG: &str = "mangahere";
const ORIGINS: &[&str] = &[SITE, "https://m.mangahere.cc"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mangahere · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/directory/{n}.htm",".manga-list-1-list li","a","a@title","img.manga-list-1-cover@src","div.pager-list-left a:last-child"],
    ["/directory/{n}.htm?latest",".manga-list-1-list li","a","a@title","img.manga-list-1-cover@src","div.pager-list-left a:last-child"],
    ["/search?page={n}&title={q}&sort&stype=1&name",".manga-list-4-list > li",".manga-list-4-item-title > a",".manga-list-4-item-title > a@title","img.manga-list-4-cover@src","div.pager-list-left a:last-child"],
];
const INFO: [&str; 6] = [".detail-info-right-title-font","img.detail-info-cover-img@src",".detail-info-right-say > a",".fullcontent",".detail-info-right-title-tip",".detail-info-right-tag-list > a"];
const INDEX: [&str; 4] = ["ul.detail-main-list > li","a","p.title3","p.title2"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "img[data-original]";
const ATTRIBUTES: &[&str] = &["data-original"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
