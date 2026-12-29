// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/manga18club and lib-multisrc/manga18.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.manga18club";
const NAME: &str = "Manga18.Club";
const LANG: &str = "en";
const SITE: &str = "https://manga18.club";
const BASE: &str = "https://manga18.club";
const SLUG: &str = "manga18club";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Manga18.Club · en · manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_manga18/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
