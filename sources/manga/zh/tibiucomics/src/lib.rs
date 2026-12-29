//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/tibiucomics and lib-multisrc/mccms (Apache-2.0).
const SITE: &str = "https://comic.tibiu.net";
const ORIGINS: &[&str] = &["https://comic.tibiu.net"];
const LANGUAGE: &str = "zh";
const NAME: &str = "TIBIU漫画";
const ID: &str = "org.omnira.zh.tibiucomics";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "TIBIU漫画 · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;
const BIKA: bool = false;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_mccms/api.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
