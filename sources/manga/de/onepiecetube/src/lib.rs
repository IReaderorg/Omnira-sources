//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/de/onepiecetube (Apache-2.0).
const SITE: &str = "https://onepiece.tube";
const ORIGINS: &[&str] = &["https://onepiece.tube"];
const LANGUAGE: &str = "de";
const NAME: &str = "OnePiece-Tube";
const ID: &str = "org.omnira.de.onepiecetube";
const KIND: &str = "manga";
const DESCRIPTION: &str = "OnePiece-Tube · de manga";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

omnira_source_sdk::export_extended_source!(reader::Reader);
