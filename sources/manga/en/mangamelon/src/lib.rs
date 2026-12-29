// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangamelon at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangamelon";
const NAME: &str = "MangaMelon";
const LANG: &str = "en";
const SITE: &str = "https://mangamelon.com";
const BASE: &str = "https://mangamelon.com";
const SLUG: &str = "mangamelon";
const ORIGINS: &[&str] = &[SITE, "https://api.mangamelon.com"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaMelon · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API:&str="https://api.mangamelon.com";

#[path = "../../../../../templates/mihon_english/catalog.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
