// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/es/noranofansub and lib-multisrc/foolslide.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.es.noranofansub";
const NAME: &str = "Nora no Fansub";
const LANG: &str = "es";
const SITE: &str = "https://www.noranofansub.com";
const BASE: &str = "https://www.noranofansub.com";
const SLUG: &str = "noranofansub";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Nora no Fansub · es · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const MODIFIER: &str = "/lector";

#[path = "../../../../../templates/mihon_foolslide/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
