// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/eggporncomics at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.eggporncomics";
const NAME: &str = "Eggporncomics";
const LANG: &str = "en";
const SITE: &str = "https://eggporncomics.com";
const BASE: &str = "https://eggporncomics.com";
const SLUG: &str = "eggporncomics";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Eggporncomics · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/category/1/anime-comics?page={n}","div.preview:has(div.name)","a:has(img)","a:has(img)","img@src","ul.ne-pe li.next:not(.disabled)"],
    ["/latest-comics?page={n}","div.preview:has(div.name)","a:has(img)","a:has(img)","img@src","ul.ne-pe li.next:not(.disabled)"],
    ["/search/{slug}?page={n}","div.preview:has(div.name)","a:has(img)","a:has(img)","img@src","ul.ne-pe li.next:not(.disabled)"],
];
const INFO: [&str; 6] = ["$slug","div.grid div.image img@src","","div.links ul","",""];
const INDEX: [&str; 4] = ["$one","","title",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "div.grid div.image img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
