// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/nihonkuni and lib-multisrc/fmreader.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.nihonkuni";
const NAME: &str = "NihonKuni";
const LANG: &str = "ja";
const SITE: &str = "https://nihonkuni.com";
const BASE: &str = "https://nihonkuni.com";
const SLUG: &str = "nihonkuni";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "NihonKuni · ja · manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_fmreader/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
