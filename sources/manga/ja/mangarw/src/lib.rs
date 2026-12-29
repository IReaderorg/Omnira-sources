//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/mangarw (Apache-2.0).
const SITE: &str = "https://mangarw.com";
const ORIGINS: &[&str] = &["https://mangarw.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Manga Rw";
const ID: &str = "org.omnira.ja.mangarw";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Rw · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
