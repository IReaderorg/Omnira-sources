//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/all/joymiihub and lib-multisrc/masonry (Apache-2.0).
const SITE: &str = "https://www.joymiihub.com";
const ORIGINS: &[&str] = &["https://www.joymiihub.com"];
const LANGUAGE: &str = "multi";
const NAME: &str = "Joymii Hub";
const ID: &str = "org.omnira.multi.joymiihub";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Joymii Hub · multi manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_masonry/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
