//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/mangakuro (Apache-2.0).
const SITE: &str = "https://mangakuro.net";
const ORIGINS: &[&str] = &["https://mangakuro.net"];
const LANGUAGE: &str = "ja";
const NAME: &str = "MangaKuro";
const ID: &str = "org.omnira.ja.mangakuro";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaKuro · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
