// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/supermega at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.supermega";
const NAME: &str = "SUPER MEGA";
const LANG: &str = "en";
const SITE: &str = "https://www.supermegacomics.com";
const BASE: &str = "https://www.supermegacomics.com";
const SLUG: &str = "supermega";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "SUPER MEGA · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_english/comics.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
