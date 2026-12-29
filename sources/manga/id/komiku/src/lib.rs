//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/komiku (Apache-2.0).
const SITE: &str = "https://komiku.org";
const ORIGINS: &[&str] = &["https://komiku.org", "https://api.komiku.org"];
const LANGUAGE: &str = "id";
const NAME: &str = "Komiku";
const ID: &str = "org.omnira.id.komiku";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Komiku · id manga";
const MATURE: bool = false;
const LATEST: bool = true;
const API: &str = "https://api.komiku.org";

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
