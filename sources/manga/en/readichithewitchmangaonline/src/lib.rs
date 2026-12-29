// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readichithewitchmangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readichithewitchmangaonline";
const NAME: &str = "Read Ichi the Witch Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww2.readichithewitch.com";
const BASE: &str = "https://ww2.readichithewitch.com";
const SLUG: &str = "readichithewitchmangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Ichi the Witch Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Ichi the Witch", "/manga/ichi-the-witch/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
