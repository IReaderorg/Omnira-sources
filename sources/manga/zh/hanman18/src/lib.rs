// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/zh/hanman18 and lib-multisrc/manga18.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.zh.hanman18";
const NAME: &str = "HANMAN18";
const LANG: &str = "zh";
const SITE: &str = "https://hanman18.com";
const BASE: &str = "https://hanman18.com";
const SLUG: &str = "hanman18";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "HANMAN18 · zh · manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_manga18/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
