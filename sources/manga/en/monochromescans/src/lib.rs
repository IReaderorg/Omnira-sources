//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/monochromescans and lib-multisrc/monochrome (Apache-2.0).
const SITE: &str = "https://manga.d34d.one";
const ORIGINS: &[&str] = &["https://manga.d34d.one", "https://api.manga.d34d.one"];
const LANGUAGE: &str = "en";
const NAME: &str = "Monochrome Scans";
const ID: &str = "org.omnira.en.monochromescans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Monochrome Scans · en manga";
const MATURE: bool = false;
const LATEST: bool = false;
const API: &str = "https://api.manga.d34d.one";

#[path = "../../../../../templates/mihon_monochrome/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
