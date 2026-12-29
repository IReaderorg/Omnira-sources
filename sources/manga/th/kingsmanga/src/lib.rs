//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/kingsmanga (Apache-2.0).
const SITE: &str = "https://www.kingsmanga.net";
const ORIGINS: &[&str] = &["https://www.kingsmanga.net"];
const LANGUAGE: &str = "th";
const NAME: &str = "KingsManga";
const ID: &str = "org.omnira.th.kingsmanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "KingsManga · th manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
