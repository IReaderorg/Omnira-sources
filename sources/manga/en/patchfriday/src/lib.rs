// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/patchfriday at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.patchfriday";
const NAME: &str = "Patch Friday";
const LANG: &str = "en";
const SITE: &str = "https://patchfriday.com";
const BASE: &str = "https://patchfriday.com";
const SLUG: &str = "patchfriday";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "comic";
const DESCRIPTION: &str = "Patch Friday · en · comic";
const MATURE: bool = false;
const LATEST: bool = false;

const ARCHIVES: &[(&str,&str,&str)] = &[
    ("/search/", "Patch Friday", "Patch Friday"),
];

#[path = "../../../../../templates/mihon_english/comic.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
