// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/toonilyme and lib-multisrc/mangak.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.toonilyme";
const NAME: &str = "ToonTop";
const LANG: &str = "en";
const SITE: &str = "https://toontop.io";
const BASE: &str = "https://toontop.io";
const SLUG: &str = "toonilyme";
const ORIGINS: &[&str] = &[SITE, API];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ToonTop · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API: &str = "https://api.toontop.io";

#[path = "../../../../../templates/mihon_mangak/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
