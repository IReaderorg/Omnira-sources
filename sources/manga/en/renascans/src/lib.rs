//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/renascans and lib-multisrc/renascans (Apache-2.0).
const SITE: &str = "https://renascans.net";
const ORIGINS: &[&str] = &["https://renascans.net"];
const LANGUAGE: &str = "en";
const NAME: &str = "Renascans";
const ID: &str = "org.omnira.en.renascans";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Renascans · en manhwa";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_renascans/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
