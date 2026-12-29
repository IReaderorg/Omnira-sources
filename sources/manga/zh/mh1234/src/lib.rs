//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/mh1234 (Apache-2.0).
const SITE: &str = "https://m.wmh1234.com";
const ORIGINS: &[&str] = &["https://m.wmh1234.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "漫画1234";
const ID: &str = "org.omnira.zh.mh1234";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "漫画1234 · zh manhua";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
