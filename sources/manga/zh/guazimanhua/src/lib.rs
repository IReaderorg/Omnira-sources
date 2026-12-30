//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/guazimanhua (Apache-2.0).
const SITE: &str = "https://www.guazimanhua.com";
const ORIGINS: &[&str] = &["https://www.guazimanhua.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "瓜子漫画";
const ID: &str = "org.omnira.zh.guazimanhua";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "瓜子漫画 · zh manhua";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Series>);
