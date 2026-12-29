//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/dingmanhua (Apache-2.0).
const SITE: &str = "https://www.dingmanhua.com";
const ORIGINS: &[&str] = &["https://www.dingmanhua.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "顶漫画";
const ID: &str = "org.omnira.zh.dingmanhua";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "顶漫画 · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
