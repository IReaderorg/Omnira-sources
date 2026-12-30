//! Manga Ruhu. Apache-2.0. Adapted from src/tr/mangaruhu and lib-multisrc/initmanga.
const SITE: &str = "https://ruhmanga.net";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "tr";
const NAME: &str = "Manga Ruhu";
const ID: &str = "org.omnira.tr.mangaruhu";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Ruhu · Türkçe · Herkese açık görsel bölümler";
const MATURE: bool = false;
const LATEST: bool = true;
const DIRECTORY: &str = "manga";
const POPULAR: &str = "manga-ranking";
const RECENT: &str = "recently-updated";
const UTC: bool = false;

#[path = "../../../../../templates/mihon_initmanga/reader.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
