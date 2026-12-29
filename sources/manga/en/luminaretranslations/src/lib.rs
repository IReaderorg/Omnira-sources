// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/luminaretranslations at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.luminaretranslations";
const NAME: &str = "Luminare Translations";
const LANG: &str = "en";
const SITE: &str = "https://luminaretranslations.com";
const BASE: &str = "https://luminaretranslations.com";
const SLUG: &str = "luminaretranslations";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Luminare Translations · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/series/","a.s-card[data-type=manga]",".",".name",".cover img@src",""],
    ["/series/","a.s-card[data-type=manga]",".",".name",".cover img@src",""],
    ["/series/","a.s-card[data-type=manga]",".",".name",".cover img@src",""],
];
const INFO: [&str; 6] = [".series-info h1",".series-cover img@src","","#synopsis .text","",".tag-row a"];
const INDEX: [&str; 4] = ["","","",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#r-content img[data-src]";
const ATTRIBUTES: &[&str] = &["data-src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
