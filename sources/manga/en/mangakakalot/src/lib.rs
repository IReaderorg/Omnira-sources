// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/mangakakalot and lib-multisrc/mangabox.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.mangakakalot";
const NAME: &str = "Mangakakalot";
const LANG: &str = "en";
const SITE: &str = "https://www.mangagoku.com";
const BASE: &str = "https://www.mangagoku.com";
const SLUG: &str = "mangakakalot";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mangakakalot · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const LEGACY: bool = false;

#[path = "../../../../../templates/mihon_mangabox/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
