//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/senmanga (Apache-2.0).
const SITE: &str = "https://raw.senmanga.com";
const ORIGINS: &[&str] = &["https://raw.senmanga.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Sen Manga";
const ID: &str = "org.omnira.ja.senmanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Sen Manga · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
