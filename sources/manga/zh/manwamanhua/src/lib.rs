//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/manwamanhua (Apache-2.0).
const SITE: &str = "https://manwacx.cc";
const ORIGINS: &[&str] = &["https://manwacx.cc"];
const LANGUAGE: &str = "zh";
const NAME: &str = "漫蛙漫画";
const ID: &str = "org.omnira.zh.manwamanhua";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "漫蛙漫画 · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Preferences>);
