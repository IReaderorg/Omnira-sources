//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/dokiraw (Apache-2.0).
const SITE: &str = "https://dokiraw.site";
const ORIGINS: &[&str] = &["https://dokiraw.site"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Dokiraw";
const ID: &str = "org.omnira.ja.dokiraw";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Dokiraw · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
