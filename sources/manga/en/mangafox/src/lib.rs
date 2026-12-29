// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangafox at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangafox";
const NAME: &str = "MangaFox";
const LANG: &str = "en";
const SITE: &str = "https://fanfox.net";
const BASE: &str = "https://fanfox.net";
const SLUG: &str = "mangafox";
const ORIGINS: &[&str] = &[SITE, "https://m.fanfox.net"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaFox · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/directory/{fox}","ul.manga-list-1-list li","a","a@title","img@src",".pager-list-left a.active + a + a"],
    ["/directory/{fox}?latest","ul.manga-list-1-list li","a","a@title","img@src",".pager-list-left a.active + a + a"],
    ["/search?title={q}&genres=&nogenres=&sort=&stype=1","ul.manga-list-4-list li","a","a@title","img@src",".pager-list-left a.active + a + a"],
];
const INFO: [&str; 6] = ["$slug",".detail-info-cover-img@src",".detail-info-right-say a","p.fullcontent",".detail-info-right-title-tip",".detail-info-right-tag-list a"];
const INDEX: [&str; 4] = ["ul.detail-main-list li a",".",".detail-main-list-main p",".detail-main-list-main p:last-child"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#viewer img";
const ATTRIBUTES: &[&str] = &["data-original"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
