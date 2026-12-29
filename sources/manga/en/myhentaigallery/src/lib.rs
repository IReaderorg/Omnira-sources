// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/myhentaigallery at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.myhentaigallery";
const NAME: &str = "MyHentaiGallery";
const LANG: &str = "en";
const SITE: &str = "https://myhentaigallery.com";
const BASE: &str = "https://myhentaigallery.com";
const SLUG: &str = "myhentaigallery";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MyHentaiGallery · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/views/{n}","div.comic-inner","a","h2","img@src","li.next"],
    ["/gpage/{n}","div.comic-inner","a","h2","img@src","li.next"],
    ["/search/{n}?query={q}","div.comic-inner","a","h2","img@src","li.next"],
];
const INFO: [&str; 6] = ["h1",".comic-listing .comic-inner img@src","","","",""];
const INDEX: [&str; 4] = ["$one","","h1",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "div.comic-thumb img[src]";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
