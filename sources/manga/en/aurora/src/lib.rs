// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/aurora at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.aurora";
const NAME: &str = "Aurora";
const LANG: &str = "en";
const SITE: &str = "https://comicaurora.com";
const BASE: &str = "https://comicaurora.com";
const SLUG: &str = "aurora";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Aurora · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_english/aurora.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
