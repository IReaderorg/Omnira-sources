//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/kanman (Apache-2.0).
const SITE: &str = "https://www.kanman.com";
const ORIGINS: &[&str] = &["https://www.kanman.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "看漫画";
const ID: &str = "org.omnira.zh.kanman";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "看漫画 · zh manhua";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
