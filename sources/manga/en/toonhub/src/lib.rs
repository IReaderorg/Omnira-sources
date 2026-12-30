// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/toonhub at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.toonhub";
const NAME: &str = "Toon Hub";
const LANG: &str = "en";
const SITE: &str = "https://toon-hub.com";
const BASE: &str = "https://toon-hub.com";
const SLUG: &str = "toonhub";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Toon Hub · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "comics";
const RECOMMENDATIONS: bool = false;

#[path = "../../../../../templates/mihon_english/editions.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
