// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/manganelo and lib-multisrc/mangabox.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.manganelo";
const NAME: &str = "Manganato";
const LANG: &str = "en";
const SITE: &str = "https://www.saiyanmanga.com";
const BASE: &str = "https://www.saiyanmanga.com";
const SLUG: &str = "manganelo";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manganato · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const LEGACY: bool = false;

#[path = "../../../../../templates/mihon_mangabox/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
