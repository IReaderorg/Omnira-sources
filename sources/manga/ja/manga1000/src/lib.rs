//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/manga1000 (Apache-2.0).
const SITE: &str = "https://hachiraw.win";
const ORIGINS: &[&str] = &["https://hachiraw.win"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Manga1000";
const ID: &str = "org.omnira.ja.manga1000";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga1000 · ja manga";
const MATURE: bool = true;
const LATEST: bool = false;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
