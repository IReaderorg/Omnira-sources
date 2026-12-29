// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/toondex at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.toondex";
const NAME: &str = "Toondex";
const LANG: &str = "en";
const SITE: &str = "https://toondex.xyz";
const BASE: &str = "https://toondex.xyz";
const SLUG: &str = "toondex";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Toondex · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/most-view/{n}/","a:has(h2.box-title)",".","h2","img@src","a:has(.fa-angle-right)"],
    ["/latest-updates/{n}/","a:has(h2.box-title)",".","h2","img@src","a:has(.fa-angle-right)"],
    ["/search/{n}/?q={q}","a:has(h2.box-title)",".","h2","img@src","a:has(.fa-angle-right)"],
];
const INFO: [&str; 6] = ["h1","img[src*='/media/']@src","","","",""];
const INDEX: [&str; 4] = ["#chapters-box li a",".",".font-medium",".font-medium + div"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "img[id^=row-]";
const ATTRIBUTES: &[&str] = &["data-src","src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
