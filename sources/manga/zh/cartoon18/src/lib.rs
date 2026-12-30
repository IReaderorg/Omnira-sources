//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/cartoon18 (Apache-2.0).
const SITE: &str = "https://www.cartoon18.com";
const ORIGINS: &[&str] = &["https://www.cartoon18.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "Cartoon18";
const ID: &str = "org.omnira.zh.cartoon18";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "Cartoon18 · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Preferences>);
