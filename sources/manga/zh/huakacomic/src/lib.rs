//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/huakacomic (Apache-2.0).
const SITE: &str = "https://app.huakacomic.com";
const ORIGINS: &[&str] = &["https://app.huakacomic.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "花咔漫畫";
const ID: &str = "org.omnira.zh.huakacomic";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "花咔漫畫 · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
