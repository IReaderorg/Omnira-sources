// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/id/manhwadesu and lib-multisrc/mangathemesia.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.id.manhwadesu";
const NAME: &str = "ManhwaDesu";
const LANG: &str = "id";
const SITE: &str = "https://manhwadesu.email";
const BASE: &str = "https://manhwadesu.email";
const SLUG: &str = "manhwadesu";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ManhwaDesu · id · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const DIRECTORY: &str = "/komik";
const PROJECT: &str = "";
const CARDS: &str = ".listupd article.md-card";
const DETAILS: &str = "article.md-series";
const TITLE: &str = ".entry-title, .ts-breadcrumb li:last-child span";
const GENRES: &str = ".md-sh-genres a";
const SUMMARY: &str = ".md-syn";
const POSTER: &str = ".md-sh-cover img";
const CHAPTERS: &str = "#chapterlist li";
const PAGES: &str = "div#readerarea img";
const DYNAMIC: bool = false;

#[path = "../../../../../templates/mihon_mangathemesia/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
