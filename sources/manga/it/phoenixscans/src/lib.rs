//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/it/phoenixscans and lib-multisrc/pizzareader (Apache-2.0).
const SITE: &str = "https://www.phoenixscans.com";
const ORIGINS: &[&str] = &["https://www.phoenixscans.com"];
const LANGUAGE: &str = "it";
const NAME: &str = "Phoenix Scans";
const ID: &str = "org.omnira.it.phoenixscans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Phoenix Scans · it manga";
const MATURE: bool = false;
const LATEST: bool = true;
const FORCE_HTTPS: bool = false;

#[path = "../../../../../templates/mihon_pizzareader/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
