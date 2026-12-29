//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/nnhanman (Apache-2.0).
const SITE: &str = "https://nnhanman.xyz";
const ORIGINS: &[&str] = &["https://nnhanman.xyz"];
const LANGUAGE: &str = "zh";
const NAME: &str = "鸟鸟韩漫";
const ID: &str = "org.omnira.zh.nnhanman";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "鸟鸟韩漫 · zh manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
