//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/kaynscans and lib-multisrc/vinetheme (Apache-2.0).
const SITE: &str = "https://kaynscans.com";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "en";
const NAME: &str = "Kayn Scans";
const ID: &str = "org.omnira.en.kaynscans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Kayn Scans · en manga";
const MATURE: bool = false;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next.rs"]
pub mod next;

#[path = "../../../../../templates/mihon_vinetheme/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
