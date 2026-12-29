// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/es/menudofansub and lib-multisrc/foolslide.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.es.menudofansub";
const NAME: &str = "Menudo-Fansub";
const LANG: &str = "es";
const SITE: &str = "https://www.menudo-fansub.com";
const BASE: &str = "https://www.menudo-fansub.com";
const SLUG: &str = "menudofansub";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Menudo-Fansub · es · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const MODIFIER: &str = "/slide";

#[path = "../../../../../templates/mihon_foolslide/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
