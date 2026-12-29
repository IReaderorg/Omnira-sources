// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/comicborder and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.comicborder";
const NAME: &str = "Comic Border";
const LANG: &str = "ja";
const SITE: &str = "https://comicborder.com";
const BASE: &str = "https://comicborder.com";
const SLUG: &str = "comicborder";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comic Border · ja · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const DEFAULT: &[&str] = &[];
const GROUPS: &[(&str, &[&str])] = &[

];
const MAGAZINES: &[(&str, &str)] = &[

];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
