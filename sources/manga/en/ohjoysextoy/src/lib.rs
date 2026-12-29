// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/ohjoysextoy at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.ohjoysextoy";
const NAME: &str = "Oh Joy Sex Toy";
const LANG: &str = "en";
const SITE: &str = "https://www.ohjoysextoy.com";
const BASE: &str = "https://www.ohjoysextoy.com";
const SLUG: &str = "ohjoysextoy";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Oh Joy Sex Toy · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/category/comic/page/{n}/",".comicthumbwrap",".comicarchiveframe > a",".comicthumbdate","img@src",".pagenav-left a"],
    ["/","#MattsRecentComicsBar > ul > div",".comicarchiveframe > a",".comicthumbdate","img@src",""],
    ["/?s={q}","h2.post-title","a","a","",""],
];
const INFO: [&str; 6] = ["meta[property='og:title']@content","meta[property='og:image']@content","","","",""];
const INDEX: [&str; 4] = ["$one","","title",".post-date"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "div.comicpane img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
