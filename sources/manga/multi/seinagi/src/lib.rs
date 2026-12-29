// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/seinagi and lib-multisrc/foolslide.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.seinagi";
const NAME: &str = "Seinagi";
const LANG: &str = "en";
const SITE: &str = "https://reader.seinagi.org.es";
const BASE: &str = "https://reader.seinagi.org.es";
const SLUG: &str = "seinagi";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Seinagi · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const MODIFIER: &str = "";

#[path = "../../../../../templates/mihon_foolslide/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
