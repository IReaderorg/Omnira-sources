//! Siyah Melek. Apache-2.0. Adapted from src/tr/siyahmelek and lib-multisrc/initmanga.
const SITE: &str = "https://siyahmelek.help";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "tr";
const NAME: &str = "Siyah Melek";
const ID: &str = "org.omnira.tr.siyahmelek";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Siyah Melek · Türkçe · Herkese açık görsel bölümler";
const MATURE: bool = true;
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
