// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/eightmusesxxx at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.eightmusesxxx";
const NAME: &str = "8Muses (unoriginal)";
const LANG: &str = "en";
const SITE: &str = "https://8muses.xxx";
const BASE: &str = "https://8muses.xxx";
const SLUG: &str = "eightmusesxxx";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "8Muses (unoriginal) · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;
const PREFIX: &str = "comics";
const RECOMMENDATIONS: bool = true;

#[path = "../../../../../templates/mihon_english/editions.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
