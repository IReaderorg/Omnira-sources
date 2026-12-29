// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/mangatimesquare and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.mangatimesquare";
const NAME: &str = "Manga Time Square";
const LANG: &str = "ja";
const SITE: &str = "https://mangatime-square.com";
const BASE: &str = "https://mangatime-square.com";
const SLUG: &str = "mangatimesquare";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Time Square · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[
    "12207421983452274168",
    "12207421983452274175",
    "12207421983452274180",
];
const GROUPS: &[(&str, &[&str])] = &[
    ("作品一覧", DEFAULT),
    ("まんがタイム", &["12207421983452274168"]),
    ("まんがホーム", &["12207421983452274175"]),
    ("まんがタイムオリジナル", &["12207421983452274180"]),
    ("Extra", &["12207421983452274185"]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
