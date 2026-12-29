// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/it/mangaworldadult and lib-multisrc/mangaworld.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.it.mangaworldadult";
const NAME: &str = "MangaworldAdult";
const LANG: &str = "it";
const SITE: &str = "https://www.mangaworldadult.org";
const BASE: &str = "https://www.mangaworldadult.org";
const SLUG: &str = "mangaworldadult";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaworldAdult · it · manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_mangaworld/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
