// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ar/goonscans and lib-multisrc/mangathemesia.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ar.goonscans";
const NAME: &str = "Goon Scans";
const LANG: &str = "ar";
const SITE: &str = "https://goonscans.org";
const BASE: &str = "https://goonscans.org";
const SLUG: &str = "goonscans";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Goon Scans · ar · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const DIRECTORY: &str = "/manga";
const PROJECT: &str = "";
const CARDS: &str = ".cover-wrapper";
const DETAILS: &str = ".webtoon-container";
const TITLE: &str = ".webtoon-title";
const GENRES: &str = ".genre-tags a";
const SUMMARY: &str = ".description-content";
const POSTER: &str = ".webtoon-cover";
const CHAPTERS: &str = "ul.chapter-list li";
const PAGES: &str = "div#readerarea img";
const DYNAMIC: bool = false;

#[path = "../../../../../templates/mihon_mangathemesia/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
