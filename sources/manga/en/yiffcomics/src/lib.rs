// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/yiffcomics at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.yiffcomics";
const NAME: &str = "Yiff Comics (unoriginal)";
const LANG: &str = "en";
const SITE: &str = "https://yiff-comics.com";
const BASE: &str = "https://yiff-comics.com";
const SLUG: &str = "yiffcomics";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Yiff Comics (unoriginal) · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/{pagequery}","main a[href^='/yiff/']:has(img)",".","p","img@src","a[aria-label='Next page']"],
    ["/{pagequery}","main a[href^='/yiff/']:has(img)",".","p","img@src","a[aria-label='Next page']"],
    ["/search/?q={q}{page}","main a[href^='/yiff/']:has(img)",".","p","img@src","a[aria-label='Next page']"],
];
const INFO: [&str; 6] = ["article h1","meta[property='og:image']@content","article a[href^='/artist/']","","","a[href^='/orientation/'], a[href^='/genre/']"];
const INDEX: [&str; 4] = ["$one","","article h1",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
