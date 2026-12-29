// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/mangabuddy and lib-multisrc/mangak.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.mangabuddy";
const NAME: &str = "MangaK";
const LANG: &str = "en";
const SITE: &str = "https://mangak.io";
const BASE: &str = "https://mangak.io";
const SLUG: &str = "mangabuddy";
const ORIGINS: &[&str] = &[SITE, API];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaK · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API: &str = "https://api.mangak.io";

#[path = "../../../../../templates/mihon_mangak/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
