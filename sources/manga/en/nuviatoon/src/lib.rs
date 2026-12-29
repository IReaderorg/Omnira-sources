// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/nuviatoon at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.nuviatoon";
const NAME: &str = "Nuvia Toon";
const LANG: &str = "en";
const SITE: &str = "https://nuviatoon.org";
const BASE: &str = "https://nuviatoon.org";
const SLUG: &str = "nuviatoon";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Nuvia Toon · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const API:&str="https://nuviatoon.org/api";

#[path = "../../../../../templates/mihon_english/catalog.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
