// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ar/lavascans and lib-multisrc/mangathemesia.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ar.lavascans";
const NAME: &str = "Lava Scans";
const LANG: &str = "ar";
const SITE: &str = "https://lavascans.com";
const BASE: &str = "https://lavascans.com";
const SLUG: &str = "lavascans";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Lava Scans · ar · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DIRECTORY: &str = "/manga";
const PROJECT: &str = "";
const CARDS: &str = ".listupd .manga-card-v";
const DETAILS: &str = "div.lh-container";
const TITLE: &str = ".lh-title";
const GENRES: &str = ".lh-genres a";
const SUMMARY: &str = "#manga-story";
const POSTER: &str = ".lh-poster img";
const CHAPTERS: &str = "#chapters-list-container .ch-item";
const PAGES: &str = "div#readerarea img";
const DYNAMIC: bool = true;

#[path = "../../../../../templates/mihon_mangathemesia/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
