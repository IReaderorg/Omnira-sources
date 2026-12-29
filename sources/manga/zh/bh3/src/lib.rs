//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/bh3 (Apache-2.0).
const SITE: &str = "https://comic.bh3.com";
const ORIGINS: &[&str] = &["https://comic.bh3.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "《崩坏3》IP站";
const ID: &str = "org.omnira.zh.bh3";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "《崩坏3》IP站 · zh manhua";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
