// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/rawinu and lib-multisrc/fmreader.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.rawinu";
const NAME: &str = "RawINU";
const LANG: &str = "ja";
const SITE: &str = "https://rawinu.com";
const BASE: &str = "https://rawinu.com";
const SLUG: &str = "rawinu";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "RawINU · ja · manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_fmreader/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
