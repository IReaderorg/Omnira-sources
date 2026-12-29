// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readberserkmanga and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readberserkmanga";
const NAME: &str = "Read Berserk Manga";
const LANG: &str = "en";
const SITE: &str = "https://readberserk.com";
const BASE: &str = "https://readberserk.com";
const SLUG: &str = "readberserkmanga";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Berserk Manga · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Berserk", "/manga/berserk/"),
    ("Guidebook", "/manga/berserk-official-guidebook/"),
    ("Colored", "/manga/berserk-colored/"),
    ("Duranki", "/manga/duranki/"),
    ("Gigantomakhia", "/manga/gigantomakhia/"),
    ("Futatabi", "/manga/futatabi/"),
    ("Berserk Spoilers & RAW", "/manga/berserk-spoilers-raw/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
