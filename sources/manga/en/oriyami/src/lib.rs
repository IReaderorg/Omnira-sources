// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/oriyami at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.oriyami";
const NAME: &str = "OriYami";
const LANG: &str = "en";
const SITE: &str = "https://oriyami.com";
const BASE: &str = "https://oriyami.com";
const SLUG: &str = "oriyami";
const ORIGINS: &[&str] = &[SITE, "https://api.oriyami.com"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "OriYami · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const API:&str="https://api.oriyami.com/api";

#[path = "../../../../../templates/mihon_english/catalog.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
