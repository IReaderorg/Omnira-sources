//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/mynimeku (Apache-2.0).
const SITE: &str = "https://www.mynimeku.com";
const ORIGINS: &[&str] = &["https://www.mynimeku.com"];
const LANGUAGE: &str = "id";
const NAME: &str = "MyNimeku";
const ID: &str = "org.omnira.id.mynimeku";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MyNimeku · id manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
