//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/ryukomik (Apache-2.0).
const SITE: &str = "https://ryukomik.com";
const ORIGINS: &[&str] = &["https://ryukomik.com", "https://api.ryukomik.com"];
const LANGUAGE: &str = "id";
const NAME: &str = "Ryukomik";
const ID: &str = "org.omnira.id.ryukomik";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Ryukomik · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
