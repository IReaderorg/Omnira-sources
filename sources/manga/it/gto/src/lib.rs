//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/it/gto and lib-multisrc/pizzareader (Apache-2.0).
const SITE: &str = "https://reader.gtothegreatsite.net";
const ORIGINS: &[&str] = &["https://reader.gtothegreatsite.net"];
const LANGUAGE: &str = "it";
const NAME: &str = "GTO The Great Site";
const ID: &str = "org.omnira.it.gto";
const KIND: &str = "manga";
const DESCRIPTION: &str = "GTO The Great Site · it manga";
const MATURE: bool = false;
const LATEST: bool = true;
const FORCE_HTTPS: bool = false;

#[path = "../../../../../templates/mihon_pizzareader/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
