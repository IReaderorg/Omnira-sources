// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/vixenlogic at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.vixenlogic";
const NAME: &str = "Vixen Logic";
const LANG: &str = "en";
const SITE: &str = "https://www.vixenlogic.com";
const BASE: &str = "https://www.vixenlogic.com";
const SLUG: &str = "vixenlogic";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "comic";
const DESCRIPTION: &str = "Vixen Logic · en · comic";
const MATURE: bool = true;
const LATEST: bool = false;

const ARCHIVES: &[(&str,&str,&str)] = &[
    ("/archives/", "Vixen Logic", "tootaloo and foxboy83"),
];

#[path = "../../../../../templates/mihon_english/comic.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
