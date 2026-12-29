// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mahouirexnohentaikarte at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mahouirexnohentaikarte";
const NAME: &str = "Mahouirexnohentaikarte";
const LANG: &str = "en";
const SITE: &str = "https://mahouirexnohentaikarte.com";
const BASE: &str = "https://mahouirexnohentaikarte.com";
const SLUG: &str = "mahouirexnohentaikarte";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mahouirexnohentaikarte · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/","","","","",""],
    ["/","","","","",""],
    ["/","","","","",""],
];
const INFO: [&str; 6] = ["h1","picture img@src","",".synopsis","","h1 ~ ul li"];
const INDEX: [&str; 4] = ["#chapters ol > li > a",".",".","time@datetime"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "img[src*='/storage/manga/chapter-']";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
