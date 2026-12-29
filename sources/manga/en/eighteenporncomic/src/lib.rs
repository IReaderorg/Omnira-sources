// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/eighteenporncomic and lib-multisrc/manga18.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.eighteenporncomic";
const NAME: &str = "18 Porn Comic";
const LANG: &str = "en";
const SITE: &str = "https://18porncomic.com";
const BASE: &str = "https://18porncomic.com";
const SLUG: &str = "eighteenporncomic";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "18 Porn Comic · en · manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_manga18/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
