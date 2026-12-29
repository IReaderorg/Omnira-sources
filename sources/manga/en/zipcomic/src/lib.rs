// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/zipcomic at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.zipcomic";
const NAME: &str = "ZipComic";
const LANG: &str = "en";
const SITE: &str = "https://www.zipcomic.com";
const BASE: &str = "https://www.zipcomic.com";
const SLUG: &str = "zipcomic";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ZipComic · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/status/ongoing?p={n}",".block-content .row.push-50-t:has(h3 > a)","h3 > a","h3 > a","img@src","ul.pagination li.active + li a"],
    ["/status/ongoing?p={n}",".block-content .row.push-50-t:has(h3 > a)","h3 > a","h3 > a","img@src","ul.pagination li.active + li a"],
    ["/search?kwd={q}&p={n}",".block-content .row.push-50-t:has(h3 > a)","h3 > a","h3 > a","img@src","ul.pagination li.active + li a"],
];
const INFO: [&str; 6] = [".block-content .col-md-9 h1",".block-content .col-md-3 > img@src","",".block-content .col-md-9 > div.push-10-t:not(:has(strong))","",""];
const INDEX: [&str; 4] = [".block-content table tr:has(td > a)","td > a","td > a","td:last-child"];
const REVERSE: bool = false;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#images img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
