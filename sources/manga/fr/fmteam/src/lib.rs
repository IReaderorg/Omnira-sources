//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/fr/fmteam and lib-multisrc/pizzareader (Apache-2.0).
const SITE: &str = "https://fmteam.fr";
const ORIGINS: &[&str] = &["https://fmteam.fr"];
const LANGUAGE: &str = "fr";
const NAME: &str = "FMTEAM";
const ID: &str = "org.omnira.fr.fmteam";
const KIND: &str = "manga";
const DESCRIPTION: &str = "FMTEAM · fr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const FORCE_HTTPS: bool = false;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_pizzareader/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
