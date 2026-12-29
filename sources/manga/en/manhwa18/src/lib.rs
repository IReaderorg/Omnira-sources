// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/manhwa18 at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.manhwa18";
const NAME: &str = "Manhwa18";
const LANG: &str = "en";
const SITE: &str = "https://manhwa18.com";
const BASE: &str = "https://manhwa18.com";
const SLUG: &str = "manhwa18";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Manhwa18 · en · manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/tim-kiem?sort=top&page={n}",".thumb-item-flow","a",".series-title a",".lazy-bg@data-bg",".pagination_wrap a.next"],
    ["/tim-kiem?sort=update&page={n}",".thumb-item-flow","a",".series-title a",".lazy-bg@data-bg",".pagination_wrap a.next"],
    ["/tim-kiem?q={q}&sort=update&page={n}",".thumb-item-flow","a",".series-title a",".lazy-bg@data-bg",".pagination_wrap a.next"],
];
const INFO: [&str; 6] = [".series-name a, .au-bento h1, .au-crumb a:last-child","","",".summary-content","",""];
const INDEX: [&str; 4] = ["div.au-chgrid a.au-chtile, ul.list-chapters > a",".",".@data-name",".au-chtile-date, .chapter-time"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#chapter-content img.lazy";
const ATTRIBUTES: &[&str] = &["data-src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
