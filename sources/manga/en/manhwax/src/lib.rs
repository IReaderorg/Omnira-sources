// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/manhwax at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.manhwax";
const NAME: &str = "ManhwaX (unoriginal)";
const LANG: &str = "en";
const SITE: &str = "https://manhwax.pro";
const BASE: &str = "https://manhwax.pro";
const SLUG: &str = "manhwax";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ManhwaX (unoriginal) · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/manga-list?sort=popular{page}",".hx-grid a.hx-card",".",".hx-title","img@src","a[rel=next]"],
    ["/manga-list{pagequery}",".hx-grid a.hx-card",".",".hx-title","img@src","a[rel=next]"],
    ["/manga-list?q={q}{page}",".hx-grid a.hx-card",".",".hx-title","img@src","a[rel=next]"],
];
const INFO: [&str; 6] = ["h1.wt-title",".wt-cover img@src","","p.wt-desc","",""];
const INDEX: [&str; 4] = [".wt-chapters a.wt-ch",".",".wt-ch-t",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
