// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/keroscans at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.keroscans";
const NAME: &str = "KeroScans";
const LANG: &str = "en";
const SITE: &str = "https://keroscans.net";
const BASE: &str = "https://keroscans.net";
const SLUG: &str = "keroscans";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "KeroScans · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/series?sort=popular&page={n}","article","a","h3",".ks-cover img@src","nav[aria-label=\"Pagination\"] a[rel=\"next\"]"],
    ["/series?sort=latest&page={n}","article","a","h3",".ks-cover img@src","nav[aria-label=\"Pagination\"] a[rel=\"next\"]"],
    ["/series/search?q={q}&page={n}","article","a","h3",".ks-cover img@src","nav[aria-label=\"Pagination\"] a[rel=\"next\"]"],
];
const INFO: [&str; 6] = ["#series-title","section[aria-label=\"Cover\"] img@src","",".ks-sp__summary","","ul[aria-label=\"Genres\"] li, ul[aria-label=\"Tags\"] li"];
const INDEX: [&str; 4] = ["#chapter-list ol li[data-access=\"free\"]","a","a@data-chapter-number","time@datetime"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "ol.ks-pages li.ks-page img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
