// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/onlythebesthentai at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.onlythebesthentai";
const NAME: &str = "Only The Best Hentai";
const LANG: &str = "en";
const SITE: &str = "https://onlythebesthentai.com";
const BASE: &str = "https://onlythebesthentai.com";
const SLUG: &str = "onlythebesthentai";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Only The Best Hentai · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/{wp}","article.post",".blog-entry-title a, .entry-title a",".blog-entry-title a, .entry-title a",".nv-post-thumbnail-wrap img@src","a.next.page-numbers"],
    ["/{wp}","article.post",".blog-entry-title a, .entry-title a",".blog-entry-title a, .entry-title a",".nv-post-thumbnail-wrap img@src","a.next.page-numbers"],
    ["/?s={q}{paged}","article.post",".blog-entry-title a, .entry-title a",".blog-entry-title a, .entry-title a",".nv-post-thumbnail-wrap img@src","a.next.page-numbers"],
];
const INFO: [&str; 6] = ["h1.manga-title",".manga-box .manga-img img@src","",".manga-info p","",""];
const INDEX: [&str; 4] = ["$one","","h1.manga-title","meta[property=\"article:published_time\"]@content"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = ".manga-gallery-wrapper figure.wp-block-image img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
