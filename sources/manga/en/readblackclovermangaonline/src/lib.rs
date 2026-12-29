// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readblackclovermangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readblackclovermangaonline";
const NAME: &str = "Read Black Clover Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://readblackclover.com";
const BASE: &str = "https://readblackclover.com";
const SLUG: &str = "readblackclovermangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Black Clover Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Black Clover", "/chapter/black-clover-chapter-one-shot/"),
    ("Fan Colored", "/manga/black-clover-colored/"),
    ("Hungry Joker", "/manga/hungry-joker/"),
    ("Gaiden", "/manga/black-clover-gaiden-quartet-knights/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
