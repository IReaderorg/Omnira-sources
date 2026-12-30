//! Ori Manga. Apache-2.0. Adapted from src/tr/orimanga and lib-multisrc/initmanga.
const SITE: &str = "https://orimanga.net";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "tr";
const NAME: &str = "Ori Manga";
const ID: &str = "org.omnira.tr.orimanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Ori Manga · Türkçe · Herkese açık görsel bölümler";
const MATURE: bool = false;
const LATEST: bool = true;
const DIRECTORY: &str = "manga";
const POPULAR: &str = "manga-siralamasi";
const RECENT: &str = "yakin-zamanda-guncellendi";
const UTC: bool = true;

#[path = "../../../../../templates/mihon_initmanga/reader.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
