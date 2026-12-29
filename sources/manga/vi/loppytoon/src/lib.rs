//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/loppytoon (Apache-2.0).
const SITE: &str = "https://loppytoonn.com";
const ORIGINS: &[&str] = &["https://loppytoonn.com"];
const LANGUAGE: &str = "vi";
const NAME: &str = "LoppyToon";
const ID: &str = "org.omnira.vi.loppytoon";
const KIND: &str = "manga";
const DESCRIPTION: &str = "LoppyToon · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
