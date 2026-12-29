// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/it/nifteam and lib-multisrc/foolslide.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.it.nifteam";
const NAME: &str = "NIFTeam";
const LANG: &str = "it";
const SITE: &str = "https://read-nifteam.info";
const BASE: &str = "https://read-nifteam.info";
const SLUG: &str = "nifteam";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "NIFTeam · it · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const MODIFIER: &str = "/slide";

#[path = "../../../../../templates/mihon_foolslide/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
