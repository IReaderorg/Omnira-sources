//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/fr/bluesolo and lib-multisrc/pizzareader (Apache-2.0).
const SITE: &str = "https://bluesolo.org";
const ORIGINS: &[&str] = &["https://bluesolo.org"];
const LANGUAGE: &str = "fr";
const NAME: &str = "Blue Solo";
const ID: &str = "org.omnira.fr.bluesolo";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Blue Solo · fr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const FORCE_HTTPS: bool = false;

#[path = "../../../../../templates/mihon_pizzareader/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
