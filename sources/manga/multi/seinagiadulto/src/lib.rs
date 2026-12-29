// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/seinagi and lib-multisrc/foolslide.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.seinagiadulto";
const NAME: &str = "Seinagi Adulto";
const LANG: &str = "es";
const SITE: &str = "https://adulto.seinagi.org.es";
const BASE: &str = "https://adulto.seinagi.org.es";
const SLUG: &str = "seinagiadulto";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Seinagi Adulto · es · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const MODIFIER: &str = "";

#[path = "../../../../../templates/mihon_foolslide/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
