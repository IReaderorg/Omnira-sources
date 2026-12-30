//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/dongmanmanhua (Apache-2.0).
const SITE: &str = "https://www.dongmanmanhua.cn";
const ORIGINS: &[&str] = &["https://www.dongmanmanhua.cn"];
const LANGUAGE: &str = "zh-Hans";
const NAME: &str = "Dongman Manhua";
const ID: &str = "org.omnira.zh.dongmanmanhua";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "Dongman Manhua · zh manhua";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Series>);
