//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/valirscans and lib-multisrc/vinetheme (Apache-2.0).
const SITE: &str = "https://valirscans.org";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "en";
const NAME: &str = "Valir Scans";
const ID: &str = "org.omnira.en.valirscans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Valir Scans · en manga";
const MATURE: bool = false;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next.rs"]
pub mod next;

#[path = "../../../../../templates/mihon_vinetheme/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
