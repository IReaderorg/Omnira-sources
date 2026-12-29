// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/arcrelight and lib-multisrc/mangadventure.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.arcrelight";
const NAME: &str = "Arc-Relight";
const LANG: &str = "en";
const SITE: &str = "https://arc-relight.com";
const BASE: &str = "https://arc-relight.com";
const SLUG: &str = "arcrelight";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Arc-Relight · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CATEGORIES: &[&str] = &[
        "4-Koma",
        "Chaos;Head",
        "Collection",
        "Comedy",
        "Drama",
        "Jubilee",
        "Mystery",
        "Psychological",
        "Robotics;Notes",
        "Romance",
        "Sci-Fi",
        "Seinen",
        "Shounen",
        "Steins;Gate",
        "Supernatural",
        "Tragedy",
];

#[path = "../../../../../templates/mihon_mangadventure/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
