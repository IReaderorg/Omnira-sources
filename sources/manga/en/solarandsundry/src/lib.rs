// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/solarandsundry at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.solarandsundry";
const NAME: &str = "Solar and Sundry";
const LANG: &str = "en";
const SITE: &str = "https://sas-api.fly.dev";
const BASE: &str = "https://sas-api.fly.dev";
const SLUG: &str = "solarandsundry";
const ORIGINS: &[&str] = &[SITE, "https://imagedelivery.net"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Solar and Sundry · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_english/comics.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
