// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/asurascans at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.asurascans";
const NAME: &str = "Asura Scans";
const LANG: &str = "en";
const SITE: &str = "https://asurascans.com";
const BASE: &str = "https://asurascans.com";
const SLUG: &str = "asurascans";
const ORIGINS: &[&str] = &[SITE, "https://api.asurascans.com"];
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Asura Scans · en · manhwa";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "provider.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
