// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangacherri at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangacherri";
const NAME: &str = "MangaCherri";
const LANG: &str = "en";
const SITE: &str = "https://mangacherri.com";
const BASE: &str = "https://mangacherri.com";
const SLUG: &str = "mangacherri";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaCherri · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/manga?sort=popular{page}","article.cherri-list-card","h2 a","h2 a","img@src","nav.pager a|Next"],
    ["/manga?sort=updated{page}","article.cherri-list-card","h2 a","h2 a","img@src","nav.pager a|Next"],
    ["/manga?q={q}{page}","article.cherri-list-card","h2 a","h2 a","img@src","nav.pager a|Next"],
];
const INFO: [&str; 6] = [".cherri-detail h1",".cherri-detail__cover img@src",".cherri-detail__copy > p > strong",".cherri-detail__description","",".cherri-detail__chips a"];
const INDEX: [&str; 4] = ["[data-chapter-list] a[data-chapter-row]",".","strong","time@datetime"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "[data-cherri-reader] img[data-page]";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
