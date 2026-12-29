// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/it/mangaworld and lib-multisrc/mangaworld.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.it.mangaworld";
const NAME: &str = "Mangaworld";
const LANG: &str = "it";
const SITE: &str = "https://www.mangaworld.me";
const BASE: &str = "https://www.mangaworld.me";
const SLUG: &str = "mangaworld";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mangaworld · it · manga";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_mangaworld/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
