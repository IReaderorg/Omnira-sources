// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/randowiz at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.randowiz";
const NAME: &str = "Randowiz";
const LANG: &str = "en";
const SITE: &str = "https://randowis.com";
const BASE: &str = "https://randowis.com";
const SLUG: &str = "randowiz";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Randowiz · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

const ARCHIVES: &[(&str, &str, &str)] = &[
    (
        "/category/we-live-in-an-mmo/",
        "Randowiz: We live in an MMO!?",
        "Randowiz",
    ),
    (
        "/category/short-comics/",
        "Randowiz: Short comics",
        "Randowiz",
    ),
    ("/category/art/", "Randowiz: Illustations", "Randowiz"),
];

#[path = "../../../../../templates/mihon_english/comic.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
