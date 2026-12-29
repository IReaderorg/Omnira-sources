// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/arvenscansnet at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.arvenscansnet";
const NAME: &str = "Arven Scans";
const LANG: &str = "en";
const SITE: &str = "https://arventoons.com";
const BASE: &str = "https://arventoons.com";
const SLUG: &str = "arvenscansnet";
const ORIGINS: &[&str] = &[SITE, "https://api.arventoons.com"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Arven Scans · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;

const PREFIX: &str = "series";
const API: &str = "https://api.arventoons.com";

#[path = "../../../../../templates/mihon_english/json.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
