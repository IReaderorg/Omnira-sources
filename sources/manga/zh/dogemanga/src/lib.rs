//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/dogemanga (Apache-2.0).
const SITE: &str = "https://dogemanga.com";
const ORIGINS: &[&str] = &["https://dogemanga.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "漫畫狗";
const ID: &str = "org.omnira.zh.dogemanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "漫畫狗 · zh manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
