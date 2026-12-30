// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/fropi at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.fropi";
const NAME: &str = "Fropi";
const LANG: &str = "en";
const SITE: &str = "https://fropi.net";
const SLUG: &str = "fropi";
const ORIGINS: &[&str] = &[SITE, "https://api.fropi.net"];
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "Public English comics on Fropi. Only currently listed chapters are available.";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_english/fropi.rs"]
mod family;
include!("../../../../../templates/mihon_mangathemesia/reader.rs");
