// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/comictrail and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.comictrail";
const NAME: &str = "Comic Trail";
const LANG: &str = "ja";
const SITE: &str = "https://comic-trail.com";
const BASE: &str = "https://comic-trail.com";
const SLUG: &str = "comictrail";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comic Trail · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[
    "13933686331794204743",
    "13933686331794204744",
    "13933686331794204745",
];
const GROUPS: &[(&str, &[&str])] = &[
    ("連載作品", DEFAULT),
    ("連載中", &["13933686331794204743"]),
    ("連載終了", &["13933686331794204744"]),
    ("読切", &["13933686331794204745"]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
