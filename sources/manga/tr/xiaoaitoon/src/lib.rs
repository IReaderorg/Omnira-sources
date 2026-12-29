//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/xiaoaitoon (Apache-2.0).
const SITE: &str = "https://xiaoaitoon.org.tr";
const ORIGINS: &[&str] = &["https://xiaoaitoon.org.tr"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Xiaoaitoon";
const ID: &str = "org.omnira.tr.xiaoaitoon";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Xiaoaitoon · tr manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
