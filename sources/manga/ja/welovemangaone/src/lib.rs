// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/welovemangaone and lib-multisrc/fmreader.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.welovemangaone";
const NAME: &str = "Love4u";
const LANG: &str = "ja";
const SITE: &str = "https://love4u.net";
const BASE: &str = "https://love4u.net";
const SLUG: &str = "welovemangaone";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Love4u · ja · manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_fmreader/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
