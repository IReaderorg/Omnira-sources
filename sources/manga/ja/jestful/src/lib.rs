//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/jestful (Apache-2.0).
const SITE: &str = "https://jestful.net";
const ORIGINS: &[&str] = &["https://jestful.net"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Jestful";
const ID: &str = "org.omnira.ja.jestful";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Jestful · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
