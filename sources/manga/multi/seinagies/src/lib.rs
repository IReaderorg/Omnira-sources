// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/seinagi and lib-multisrc/foolslide.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.seinagies";
const NAME: &str = "Seinagi";
const LANG: &str = "es";
const SITE: &str = "https://online.seinagi.org.es";
const BASE: &str = "https://online.seinagi.org.es";
const SLUG: &str = "seinagies";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Seinagi · es · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const MODIFIER: &str = "";

#[path = "../../../../../templates/mihon_foolslide/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
