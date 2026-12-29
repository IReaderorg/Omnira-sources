// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangahen at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangahen";
const NAME: &str = "Gensura";
const LANG: &str = "en";
const SITE: &str = "https://gensura.net";
const BASE: &str = "https://gensura.net";
const SLUG: &str = "mangahen";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Gensura · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/advanced-search/?search=1&type=0&sort=1&page={n}","a[href^='/manga/']",".","h2","img@src","a[href*=page]"],
    ["/advanced-search/?search=1&type=0&sort=2&page={n}","a[href^='/manga/']",".","h2","img@src","a[href*=page]"],
    ["/advanced-search/?name={q}&search=1{page}","a[href^='/manga/']",".","h2","img@src","a[href*=page]"],
];
const INFO: [&str; 6] = ["h1.font-semibold","img[src*=thumbnail].w-96@src","a[href*='/authors/']","","","a[href*='/tags/']"];
const INDEX: [&str; 4] = ["div.gap-1 > ul li","a","a",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "img[src*=images]:not(img[src*=thumbnail]).w-full, img[data-src*=images]";
const ATTRIBUTES: &[&str] = &["data-src","src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
