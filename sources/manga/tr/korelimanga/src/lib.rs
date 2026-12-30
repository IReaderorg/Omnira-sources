//! Koreli Manga. Apache-2.0. Adapted from src/tr/korelimanga and lib-multisrc/initmanga.
const SITE: &str = "https://korelimanga.com";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "tr";
const NAME: &str = "Koreli Manga";
const ID: &str = "org.omnira.tr.korelimanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Koreli Manga · Türkçe · Herkese açık görsel bölümler";
const MATURE: bool = false;
const LATEST: bool = true;
const DIRECTORY: &str = "manga";
const POPULAR: &str = "manga-ranking";
const RECENT: &str = "recently-updated";
const UTC: bool = true;

#[path = "../../../../../templates/mihon_initmanga/reader.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
