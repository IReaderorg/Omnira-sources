//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/shinigami (Apache-2.0).
const SITE: &str = "https://s1.shinigami.mx";
const ORIGINS: &[&str] = &["https://s1.shinigami.mx", "https://api.shinigami.io"];
const LANGUAGE: &str = "id";
const NAME: &str = "Shinigami";
const ID: &str = "org.omnira.id.shinigami";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Shinigami · id manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
