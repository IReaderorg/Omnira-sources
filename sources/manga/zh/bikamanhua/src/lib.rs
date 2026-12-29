//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/bikamanhua and lib-multisrc/mccms (Apache-2.0).
const SITE: &str = "https://m.bikamanhua.com";
const ORIGINS: &[&str] = &["https://m.bikamanhua.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "哔咔漫画 (unoriginal)";
const ID: &str = "org.omnira.zh.bikamanhua";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "哔咔漫画 (unoriginal) · zh manhua";
const MATURE: bool = false;
const LATEST: bool = true;
const BIKA: bool = true;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_mccms/api.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
