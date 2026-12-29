// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangastash at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangastash";
const NAME: &str = "Mangastash";
const LANG: &str = "en";
const SITE: &str = "https://mangastash.org";
const BASE: &str = "https://mangastash.org";
const SLUG: &str = "mangastash";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mangastash · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/browse/?sort=popular-month{page}",".series-grid a.series-card",".","h3","img@src",".pagination a.page-next"],
    ["/browse/?sort=latest{page}",".series-grid a.series-card",".","h3","img@src",".pagination a.page-next"],
    ["/search?q={q}{page}","a.search-result-row",".","h3","img@src",".pagination a.page-next"],
];
const INFO: [&str; 6] = [".series-page .series-meta h1",".series-page .series-cover img@src",".series-author",".series-description",".series-badges .badge:not(.lang-badge)",".series-tags .tag-group a.tag-chip"];
const INDEX: [&str; 4] = ["#chapter-list a.chapter-row",".",".chapter-num",""];
const REVERSE: bool = false;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#reader-pages .reader-page img[data-src]";
const ATTRIBUTES: &[&str] = &["data-src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
