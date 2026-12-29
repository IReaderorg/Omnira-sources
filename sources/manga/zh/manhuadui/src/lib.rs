//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/manhuadui and lib-multisrc/sinmh (Apache-2.0).
const SITE: &str = "https://www.ykmh.net";
const ORIGINS: &[&str] = &["https://www.ykmh.net", "https://m.ykmh.net"];
const LANGUAGE: &str = "zh";
const NAME: &str = "优酷漫画";
const ID: &str = "org.omnira.zh.manhuadui";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "优酷漫画 · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;
const MOBILE: &str = "https://m.ykmh.net";
const PHONE_PAGER: bool = false;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_sinmh/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
