//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/daysneo (Apache-2.0).
const SITE: &str = "https://daysneo.com";
const ORIGINS: &[&str] = &["https://daysneo.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "DAYS NEO";
const ID: &str = "org.omnira.ja.daysneo";
const KIND: &str = "manga";
const DESCRIPTION: &str = "DAYS NEO · ja manga";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
