// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/comichubfree at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.comichubfree";
const NAME: &str = "ComicHubFree";
const LANG: &str = "en";
const SITE: &str = "https://comichubfree.com";
const BASE: &str = "https://comichubfree.com";
const SLUG: &str = "comichubfree";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ComicHubFree · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/popular-comic?page={n}",".movie-list-index > .cartoon-box:has(.detail)","a","h3","img@src","ul.pagination a[rel=next]:not(hidden)"],
    ["/new-comic?page={n}",".movie-list-index > .cartoon-box:has(.detail)","a","h3","img@src","ul.pagination a[rel=next]:not(hidden)"],
    ["/search-comic?key={q}&page={n}",".movie-list-index > .cartoon-box:has(.detail)","a","h3","img@src","ul.pagination a[rel=next]:not(hidden)"],
];
const INFO: [&str; 6] = ["$slug","div.series-info img@src","","div#film-content","",""];
const INDEX: [&str; 4] = ["div.episode-list > div > table > tbody > tr","a","a","td:last-of-type"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "img.chapter_img";
const ATTRIBUTES: &[&str] = &["data-src","src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
