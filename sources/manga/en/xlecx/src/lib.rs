// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/xlecx at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.xlecx";
const NAME: &str = "XlecX";
const LANG: &str = "en";
const SITE: &str = "https://xlecx.one";
const BASE: &str = "https://xlecx.one";
const SLUG: &str = "xlecx";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "XlecX · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/f/sort=news_read/order=desc/{wp}","#dle-content > a.thumb",".","img@alt","img@src","#pagination > .pagination__pages > a|Next"],
    ["/f/sort=date/order=desc/{wp}","#dle-content > a.thumb",".","img@alt","img@src","#pagination > .pagination__pages > a|Next"],
    ["/index.php?do=search&subaction=search&search_start={n}&full_search=0&story={q}","#dle-content > a.thumb",".","img@alt","img@src","#pagination > .pagination__pages > a|Next"],
];
const INFO: [&str; 6] = ["h1","meta[property=\"og:image\"]@content","","","",""];
const INDEX: [&str; 4] = ["$one","","h1",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#content-2 > .imagegall23 > img";
const ATTRIBUTES: &[&str] = &["data-src","src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
