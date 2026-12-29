// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/ilikecomix at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.ilikecomix";
const NAME: &str = "ILikeComix";
const LANG: &str = "en";
const SITE: &str = "https://ilikecomix.com";
const BASE: &str = "https://ilikecomix.com";
const SLUG: &str = "ilikecomix";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ILikeComix · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/king-porn-comics/{wp}","article","h2.post-title a","h2.post-title a","figure.post-image img@src","a.nextp"],
    ["/king-porn-comics/{wp}","article","h2.post-title a","h2.post-title a","figure.post-image img@src","a.nextp"],
    ["/{wpbare}?s={q}","article","h2.post-title a","h2.post-title a","figure.post-image img@src","a.nextp"],
];
const INFO: [&str; 6] = ["h1.post-title","meta[property=\"og:image\"]@content","","meta[property=\"og:description\"]@content","","a[rel=tag]"];
const INDEX: [&str; 4] = ["$one","","h1.post-title",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "figure[data-pswp-src]";
const ATTRIBUTES: &[&str] = &["data-pswp-src","data-src","data-lazy-src","src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
