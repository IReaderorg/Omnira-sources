//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/kumaraw (Apache-2.0).
const SITE: &str = "https://kumaraw.com";
const ORIGINS: &[&str] = &["https://kumaraw.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Kumaraw";
const ID: &str = "org.omnira.ja.kumaraw";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Kumaraw · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_regional/text64.rs"]
mod text64;

omnira_source_sdk::export_extended_source!(reader::Reader);
