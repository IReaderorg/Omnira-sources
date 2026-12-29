//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/utifa (Apache-2.0).
const SITE: &str = "https://bx.yaimer.com";
const ORIGINS: &[&str] = &["https://bx.yaimer.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "Utifa";
const ID: &str = "org.omnira.zh.utifa";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "Utifa · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
