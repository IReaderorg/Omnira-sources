// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/porncomix at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.porncomix";
const NAME: &str = "PornComix";
const LANG: &str = "en";
const SITE: &str = "https://bestporncomix.com";
const BASE: &str = "https://bestporncomix.com";
const SLUG: &str = "porncomix";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "PornComix · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/allmultking/{wp}","#loops-wrapper article","h2.post-title a","h2.post-title a","img@src","a.nextp"],
    ["/allmultking/{wp}","#loops-wrapper article","h2.post-title a","h2.post-title a","img@src","a.nextp"],
    ["/{wpbare}?s={q}","#loops-wrapper article","h2.post-title a","h2.post-title a","img@src","a.nextp"],
];
const INFO: [&str; 6] = ["h1.post-title, h1.entry-title","","","","","a[rel=tag], .post-tags a, .tags-links a"];
const INDEX: [&str; 4] = ["$one","","h1.post-title, h1.entry-title",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = ".pswp-gallery__item";
const ATTRIBUTES: &[&str] = &["data-pswp-src","data-src","src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
