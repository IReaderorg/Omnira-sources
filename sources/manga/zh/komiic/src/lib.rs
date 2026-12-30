//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/komiic (Apache-2.0).
const SITE: &str = "https://komiic.com";
const ORIGINS: &[&str] = &["https://komiic.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "Komiic";
const ID: &str = "org.omnira.zh.komiic";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Komiic · zh manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Preferences>);
