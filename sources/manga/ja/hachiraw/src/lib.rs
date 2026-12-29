//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/hachiraw (Apache-2.0).
const SITE: &str = "https://hachiraw.net";
const ORIGINS: &[&str] = &["https://hachiraw.net", "https://cdn.hachiraw.net"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Hachiraw";
const ID: &str = "org.omnira.ja.hachiraw";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hachiraw · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
