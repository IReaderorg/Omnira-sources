// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/oglaf at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.oglaf";
const NAME: &str = "Oglaf";
const LANG: &str = "en";
const SITE: &str = "https://www.oglaf.com";
const BASE: &str = "https://www.oglaf.com";
const SLUG: &str = "oglaf";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "comic";
const DESCRIPTION: &str = "Oglaf · en · comic";
const MATURE: bool = true;
const LATEST: bool = false;

const ARCHIVES: &[(&str,&str,&str)] = &[
    ("/archive/", "Oglaf", "Trudy Cooper & Doug Bayne"),
];

#[path = "../../../../../templates/mihon_english/comic.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
