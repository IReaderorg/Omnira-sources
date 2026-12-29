// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/xyzcomics at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.xyzcomics";
const NAME: &str = "XYZ Comics";
const LANG: &str = "en";
const SITE: &str = "https://xyzcomics.com";
const BASE: &str = "https://xyzcomics.com";
const SLUG: &str = "xyzcomics";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "XYZ Comics · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/allsexkomix/{wp}","article.post","figure.post-image a","h2.post-title a","figure.post-image img.wp-post-image@src","a.nextp, .pagenav a.next, a.page-numbers.next, a[rel=next]"],
    ["/allsexkomix/{wp}","article.post","figure.post-image a","h2.post-title a","figure.post-image img.wp-post-image@src","a.nextp, .pagenav a.next, a.page-numbers.next, a[rel=next]"],
    ["/{wp}?s={q}","article.post","figure.post-image a","h2.post-title a","figure.post-image img.wp-post-image@src","a.nextp, .pagenav a.next, a.page-numbers.next, a[rel=next]"],
];
const INFO: [&str; 6] = ["h1.post-title a, h1.post-title","","","","","a.post-tag-button"];
const INDEX: [&str; 4] = ["$one","","h1.post-title a, h1.post-title",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = ".pswp-gallery .pswp-gallery__item a[href]";
const ATTRIBUTES: &[&str] = &["href"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
