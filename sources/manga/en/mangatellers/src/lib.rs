// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/mangatellers and lib-multisrc/foolslide.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.mangatellers";
const NAME: &str = "Mangatellers";
const LANG: &str = "en";
const SITE: &str = "https://reader.mangatellers.gr";
const BASE: &str = "https://reader.mangatellers.gr";
const SLUG: &str = "mangatellers";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mangatellers · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const MODIFIER: &str = "";

#[path = "../../../../../templates/mihon_foolslide/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
