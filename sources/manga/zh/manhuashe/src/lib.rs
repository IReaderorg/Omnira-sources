//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/manhuashe (Apache-2.0).
const SITE: &str = "https://www.311s.com";
const ORIGINS: &[&str] = &["https://www.311s.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "漫画社";
const ID: &str = "org.omnira.zh.manhuashe";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "漫画社 · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
