//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/pramramadhan (Apache-2.0).
const SITE: &str = "https://01.pramramadhan.my.id";
const ORIGINS: &[&str] = &["https://01.pramramadhan.my.id"];
const LANGUAGE: &str = "id";
const NAME: &str = "Pramramadhan";
const ID: &str = "org.omnira.id.pramramadhan";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Pramramadhan · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
