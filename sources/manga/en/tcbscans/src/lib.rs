// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/tcbscans at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.tcbscans";
const NAME: &str = "TCB Scans";
const LANG: &str = "en";
const SITE: &str = "https://tcbonepiecechapters.com";
const BASE: &str = "https://tcbonepiecechapters.com";
const SLUG: &str = "tcbscans";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "TCB Scans · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/projects","div.bg-card","a[href].text-white","a[href].text-white","img@src",""],
    ["/projects","div.bg-card","a[href].text-white","a[href].text-white","img@src",""],
    ["/projects","div.bg-card","a[href].text-white","a[href].text-white","img@src",""],
];
const INFO: [&str; 6] = ["div.order-1 h1","div.order-1 img@src","","div.order-1 p","",""];
const INDEX: [&str; 4] = ["div.grid a",".","div.font-bold:not(.flex)",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "picture img, .image-container img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
