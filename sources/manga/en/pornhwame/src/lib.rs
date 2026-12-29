// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/pornhwame at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.pornhwame";
const NAME: &str = "Pornhwa.me";
const LANG: &str = "en";
const SITE: &str = "https://pornhwa.me";
const BASE: &str = "https://pornhwa.me";
const SLUG: &str = "pornhwame";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Pornhwa.me · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/trending{pathpage}/","#komikbaru [itemtype$=ComicSeries]","a[itemprop=url][title]","[itemprop=name]","img@src","link[rel=next]"],
    ["/latest-update{pathpage}/","#komikbaru [itemtype$=ComicSeries]","a[itemprop=url][title]","[itemprop=name]","img@src","link[rel=next]"],
    ["/search/{q}/","#komikbaru [itemtype$=ComicSeries]","a[itemprop=url][title]","[itemprop=name]","img@src","link[rel=next]"],
];
const INFO: [&str; 6] = ["article h1","[itemprop=image] img@src","","","","article a[href^='/genre/']"];
const INDEX: [&str; 4] = ["ul#chapter-list > li[data-ch]","a","a span",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "img.chapter-img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
