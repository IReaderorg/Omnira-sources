//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/komikav (Apache-2.0).
const SITE: &str = "https://komikav.net";
const ORIGINS: &[&str] = &["https://komikav.net"];
const LANGUAGE: &str = "id";
const NAME: &str = "Komik AV";
const ID: &str = "org.omnira.id.komikav";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Komik AV · id manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
