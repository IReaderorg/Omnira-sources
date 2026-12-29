//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/hanime1 (Apache-2.0).
const SITE: &str = "https://hanimeone.me";
const ORIGINS: &[&str] = &["https://hanimeone.me"];
const LANGUAGE: &str = "zh";
const NAME: &str = "Hanime1.me";
const ID: &str = "org.omnira.zh.hanime1";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hanime1.me · zh manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
