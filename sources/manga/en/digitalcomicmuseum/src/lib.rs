// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/digitalcomicmuseum at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.digitalcomicmuseum";
const NAME: &str = "Digital Comic Museum";
const LANG: &str = "en";
const SITE: &str = "https://digitalcomicmuseum.com";
const BASE: &str = "https://digitalcomicmuseum.com";
const SLUG: &str = "digitalcomicmuseum";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Digital Comic Museum · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_english/comics.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
