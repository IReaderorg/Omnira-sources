// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/assortedscans and lib-multisrc/mangadventure.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.assortedscans";
const NAME: &str = "Assorted Scans";
const LANG: &str = "en";
const SITE: &str = "https://assortedscans.com";
const BASE: &str = "https://assortedscans.com";
const SLUG: &str = "assortedscans";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Assorted Scans · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CATEGORIES: &[&str] = &[
            "4-Koma",
            "Action",
            "Adventure",
            "Comedy",
            "Doujinshi",
            "Drama",
            "Ecchi",
            "Fantasy",
            "Gender Bender",
            "Harem",
            "Hentai",
            "Historical",
            "Horror",
            "Josei",
            "Martial Arts",
            "Mecha",
            "Mystery",
            "Psychological",
            "Romance",
            "School Life",
            "Sci-Fi",
            "Seinen",
            "Shoujo",
            "Shoujo Ai",
            "Shounen",
            "Shounen Ai",
            "Slice of Life",
            "Smut",
            "Sports",
            "Supernatural",
            "Tragedy",
            "Yaoi",
            "Yuri",
];

#[path = "../../../../../templates/mihon_mangadventure/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
