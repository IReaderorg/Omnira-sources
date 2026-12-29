// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/toongrab at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.toongrab";
const NAME: &str = "ToonGrab";
const LANG: &str = "en";
const SITE: &str = "https://toongrab.com";
const BASE: &str = "https://toongrab.com";
const SLUG: &str = "toongrab";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ToonGrab · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;

const PREFIX: &str = "manga";
const API: &str = "https://toongrab.com/api";

#[path = "../../../../../templates/mihon_english/json.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
