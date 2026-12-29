// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/es/bloomscans and lib-multisrc/mangathemesia.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.es.bloomscans";
const NAME: &str = "Bloom Scans";
const LANG: &str = "es";
const SITE: &str = "https://bloomscans.com";
const BASE: &str = "https://bloomscans.com";
const SLUG: &str = "bloomscans";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Bloom Scans · es · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const DIRECTORY: &str = "/series";
const PROJECT: &str = "";
const CARDS: &str = ".utao .uta .imgu, .listupd .bs .bsx, .listo .bs .bsx";
const DETAILS: &str = "div.bigcontent, div.animefull, div.main-info, div.postbody";
const TITLE: &str = ".lrs-title";
const GENRES: &str = ".lrs-genre";
const SUMMARY: &str = ".lrs-syn-wrap";
const POSTER: &str = "img.lrs-cover";
const CHAPTERS: &str = "#lrs-native-chapterlist li";
const PAGES: &str = "div#readerarea img";
const DYNAMIC: bool = false;

#[path = "../../../../../templates/mihon_mangathemesia/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
