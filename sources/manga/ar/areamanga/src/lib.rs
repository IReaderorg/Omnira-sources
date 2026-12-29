// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ar/areamanga and lib-multisrc/mangathemesia.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ar.areamanga";
const NAME: &str = "Area Manga";
const LANG: &str = "ar";
const SITE: &str = "https://ar.kenmanga.com";
const BASE: &str = "https://ar.kenmanga.com";
const SLUG: &str = "areamanga";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Area Manga · ar · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DIRECTORY: &str = "/manga";
const PROJECT: &str = "";
const CARDS: &str = ".listupd .manga-card-v";
const DETAILS: &str = "div.legendary-single-page";
const TITLE: &str = ".manga-title-large";
const GENRES: &str = "div.filter-tags a";
const SUMMARY: &str = "div.story-text";
const POSTER: &str = ".manga-poster img";
const CHAPTERS: &str = "#chapters-list-container .ch-item";
const PAGES: &str = "div#readerarea img";
const DYNAMIC: bool = false;

#[path = "../../../../../templates/mihon_mangathemesia/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
