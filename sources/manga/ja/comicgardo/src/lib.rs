// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/comicgardo and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.comicgardo";
const NAME: &str = "Comic Gardo";
const LANG: &str = "ja";
const SITE: &str = "https://comic-gardo.com";
const BASE: &str = "https://comic-gardo.com";
const SLUG: &str = "comicgardo";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comic Gardo · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &["10834108156664921090"];
const GROUPS: &[(&str, &[&str])] = &[
    ("連載作品", DEFAULT),
    ("アンソロジー・読切", &["2551460909910482483"]),
    ("連載終了作品", &["10834108156664921091"]),
];
const MAGAZINES: &[(&str, &str)] = &[

];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
