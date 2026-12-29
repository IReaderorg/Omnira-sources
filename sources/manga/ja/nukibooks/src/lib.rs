//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/nukibooks (Apache-2.0).
const SITE: &str = "https://nukibooks.com";
const ORIGINS: &[&str] = &["https://nukibooks.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "ヌキブックス";
const ID: &str = "org.omnira.ja.nukibooks";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ヌキブックス · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/oneshot.rs"]
mod oneshot;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
