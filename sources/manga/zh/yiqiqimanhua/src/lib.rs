//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/yiqiqimanhua (Apache-2.0).
const SITE: &str = "https://www.177pica.com";
const ORIGINS: &[&str] = &["https://www.177pica.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "177漫畫";
const ID: &str = "org.omnira.zh.yiqiqimanhua";
const KIND: &str = "manga";
const DESCRIPTION: &str = "177漫畫 · zh manga";
const MATURE: bool = true;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
