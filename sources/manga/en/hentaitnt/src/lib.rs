// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/hentaitnt at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.hentaitnt";
const NAME: &str = "HentaiTnT";
const LANG: &str = "en";
const SITE: &str = "https://hentaitnt.net";
const BASE: &str = "https://hentaitnt.net";
const SLUG: &str = "hentaitnt";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiTnT · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/recommended/{wpbare}",".comic-card a",".",".@title","img@src","a[title=Next]"],
    ["/latest-updates/{wpbare}",".comic-card a",".",".@title","img@src","a[title=Next]"],
    ["/{wpbare}?s={q}",".comic-card a",".",".@title","img@src","a[title=Next]"],
];
const INFO: [&str; 6] = ["$slug","","i[title=Artists] + span a","#synopsisText","span:has(i[title=Status])",".genre-item"];
const INDEX: [&str; 4] = ["","","",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = ".page-image";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
