// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/rawlh and lib-multisrc/fmreader.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.rawlh";
const NAME: &str = "WeLoveManga";
const LANG: &str = "ja";
const SITE: &str = "https://weloma.net";
const BASE: &str = "https://weloma.net";
const SLUG: &str = "rawlh";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "WeLoveManga · ja · manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_fmreader/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
