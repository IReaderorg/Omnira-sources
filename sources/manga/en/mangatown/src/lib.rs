// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangatown at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangatown";
const NAME: &str = "Mangatown";
const LANG: &str = "en";
const SITE: &str = "https://www.mangatown.com";
const BASE: &str = "https://www.mangatown.com";
const SLUG: &str = "mangatown";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mangatown · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/directory/0-0-0-0-0-0/{n}.htm","li:has(a.manga_cover)","p.title a","p.title a","img@src",""],
    ["/latest/{n}.htm","li:has(a.manga_cover)","p.title a","p.title a","img@src",""],
    ["/search?page={n}&name={q}","li:has(a.manga_cover)","p.title a","p.title a","img@src",""],
];
const INFO: [&str; 6] = ["div.article_content h1","div.detail_info img@src","","span#show","",""];
const INDEX: [&str; 4] = ["ul.chapter_list li","a","a","span.time"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "div#viewer img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
