// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/manhwah at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.manhwah";
const NAME: &str = "ManhwaH";
const LANG: &str = "en";
const SITE: &str = "https://manhwah.com";
const BASE: &str = "https://manhwah.com";
const SLUG: &str = "manhwah";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ManhwaH · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const PREFIX: &str = "title-detail";
const API: &str = "https://manhwah.com/api";

#[path = "../../../../../templates/mihon_english/json.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
