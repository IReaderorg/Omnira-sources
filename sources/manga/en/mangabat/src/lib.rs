// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/mangabat and lib-multisrc/mangabox.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.mangabat";
const NAME: &str = "Mangabat";
const LANG: &str = "en";
const SITE: &str = "https://www.mangabats.com";
const BASE: &str = "https://www.mangabats.com";
const SLUG: &str = "mangabat";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mangabat · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const LEGACY: bool = true;

#[path = "../../../../../templates/mihon_mangabox/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
