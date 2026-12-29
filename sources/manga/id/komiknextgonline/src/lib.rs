//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/komiknextgonline (Apache-2.0).
const SITE: &str = "https://komiknextgonline.com";
const ORIGINS: &[&str] = &["https://komiknextgonline.com"];
const LANGUAGE: &str = "id";
const NAME: &str = "Komik Next G Online";
const ID: &str = "org.omnira.id.komiknextgonline";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Komik Next G Online · id manga";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
