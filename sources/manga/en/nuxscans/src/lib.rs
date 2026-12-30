// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/nuxscans at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.nuxscans";
const NAME: &str = "Nux Scans";
const LANG: &str = "en";
const SITE: &str = "https://nuxscans-comics.blogspot.com";
const BASE: &str = "https://nuxscans-comics.blogspot.com";
const SLUG: &str = "nuxscans";
const ORIGINS: &[&str] = &[SITE, "https://nuxscans.blogspot.com"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Nux Scans · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    [
        "/",
        ".index-post",
        ".post-title a",
        ".post-title a",
        ".post-thumb@data-src|src",
        "",
    ],
    [
        "/",
        ".index-post",
        ".post-title a",
        ".post-title a",
        ".post-thumb@data-src|src",
        "",
    ],
    [
        "/search?q={q}",
        ".index-post",
        ".post-title a",
        ".post-title a",
        ".post-thumb@data-src|src",
        "",
    ],
];
const INFO: [&str; 6] = [
    "h1.post-title",
    ".post-thumbnail img@src",
    "",
    "",
    "",
    ".post-tab-genre .post-genre a",
];
const INDEX: [&str; 4] = [".row-chapters .list-item a", ".", ".", ""];
const REVERSE: bool = false;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = ".post-body img:not(.watermark), .holder img:not(.watermark)";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const CHOICES: &[ChoiceSet] = &[];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
