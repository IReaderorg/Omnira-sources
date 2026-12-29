// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/nortverse at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.nortverse";
const NAME: &str = "Nortverse";
const LANG: &str = "en";
const SITE: &str = "https://nortverse.com";
const BASE: &str = "https://nortverse.com";
const SLUG: &str = "nortverse";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "comic";
const DESCRIPTION: &str = "Nortverse · en · comic";
const MATURE: bool = true;
const LATEST: bool = false;

const ARCHIVES: &[(&str,&str,&str)] = &[
    ("/comic/", "Nortverse", "nortuet"),
];

#[path = "../../../../../templates/mihon_english/comic.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
