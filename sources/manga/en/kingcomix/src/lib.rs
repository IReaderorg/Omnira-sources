// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/kingcomix at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.kingcomix";
const NAME: &str = "KingComiX";
const LANG: &str = "en";
const SITE: &str = "https://kingcomix.com";
const BASE: &str = "https://kingcomix.com";
const SLUG: &str = "kingcomix";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "KingComiX · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/{wp}","div.entry, article.thumb-block","h2.information a, a[title]","h2.information a, a[title]@title","img@src",".pagination a"],
    ["/{wp}","div.entry, article.thumb-block","h2.information a, a[title]","h2.information a, a[title]@title","img@src",".pagination a"],
    ["/{wp}?s={q}","div.entry, article.thumb-block","h2.information a, a[title]","h2.information a, a[title]@title","img@src",".pagination a"],
];
const INFO: [&str; 6] = ["h1.singleTitle-h1, h1.widget-title","meta[property=\"og:image\"]@content","meta[name=author]@content","","",".caTotal .tagsPost a.taxLink"];
const INDEX: [&str; 4] = ["$one","","h1.singleTitle-h1, h1.widget-title","meta[property=\"article:published_time\"]@content"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = ".entry-content img";
const ATTRIBUTES: &[&str] = &["data-src","src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
