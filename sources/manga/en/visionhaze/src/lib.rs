// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/visionhaze at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.visionhaze";
const NAME: &str = "Vision Haze";
const LANG: &str = "en";
const SITE: &str = "https://www.visionhaze.com";
const BASE: &str = "https://www.visionhaze.com";
const SLUG: &str = "visionhaze";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "comic";
const DESCRIPTION: &str = "Vision Haze · en · comic";
const MATURE: bool = false;
const LATEST: bool = false;

const ARCHIVES: &[(&str,&str,&str)] = &[
    ("/archive/", "Vision Haze", "Yttrium"),
];

#[path = "../../../../../templates/mihon_english/comic.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
