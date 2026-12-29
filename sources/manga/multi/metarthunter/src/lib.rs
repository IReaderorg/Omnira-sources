//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/all/metarthunter and lib-multisrc/masonry (Apache-2.0).
const SITE: &str = "https://www.metarthunter.com";
const ORIGINS: &[&str] = &["https://www.metarthunter.com"];
const LANGUAGE: &str = "multi";
const NAME: &str = "Metart Hunter";
const ID: &str = "org.omnira.multi.metarthunter";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Metart Hunter · multi manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_masonry/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
