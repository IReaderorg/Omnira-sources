// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/deathtollscans and lib-multisrc/foolslide.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.deathtollscans";
const NAME: &str = "Death Toll Scans";
const LANG: &str = "en";
const SITE: &str = "https://reader.deathtollscans.net";
const BASE: &str = "https://reader.deathtollscans.net";
const SLUG: &str = "deathtollscans";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Death Toll Scans · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const MODIFIER: &str = "";

#[path = "../../../../../templates/mihon_foolslide/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
