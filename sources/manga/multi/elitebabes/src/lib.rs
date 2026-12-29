//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/all/elitebabes and lib-multisrc/masonry (Apache-2.0).
const SITE: &str = "https://www.elitebabes.com";
const ORIGINS: &[&str] = &["https://www.elitebabes.com"];
const LANGUAGE: &str = "multi";
const NAME: &str = "Elite Babes";
const ID: &str = "org.omnira.multi.elitebabes";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Elite Babes · multi manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_masonry/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
