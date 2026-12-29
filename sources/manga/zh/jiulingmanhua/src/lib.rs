//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/jiulingmanhua and lib-multisrc/sinmh (Apache-2.0).
const SITE: &str = "https://www.90mh.cc";
const ORIGINS: &[&str] = &["https://www.90mh.cc", "https://m.90mh.cc"];
const LANGUAGE: &str = "zh";
const NAME: &str = "90漫画网";
const ID: &str = "org.omnira.zh.jiulingmanhua";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "90漫画网 · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;
const MOBILE: &str = "https://m.90mh.cc";
const PHONE_PAGER: bool = true;
#[path = "../../../../../templates/mihon_sinmh/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
