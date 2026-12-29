// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/jmanga and lib-multisrc/mangareader.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.jmanga";
const NAME: &str = "Jmanga";
const LANG: &str = "ja";
const SITE: &str = "https://jmanga.review";
const BASE: &str = "https://jmanga.review";
const SLUG: &str = "jmanga";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Jmanga · ja · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const OPTIONS: &[(&str, &[(&str, &str)])] = &[
    (
        "sort",
        &[
            ("default", "default"),
            ("latest-updated", "latest-updated"),
            ("most-viewed", "most-viewed"),
            ("title-az", "title-az"),
            ("title-za", "title-za"),
        ],
    ),
    (
        "type",
        &[
            ("全て", "all"),
            ("Raw Manga", "Raw Manga"),
            ("女性マンガ", "女性マンガ"),
            ("少女マンガ", "少女マンガ"),
            ("少年マンガ", "少年マンガ"),
            ("青年マンガ", "青年マンガ"),
        ],
    ),
];

#[path = "../../../../../templates/mihon_mangareader/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
