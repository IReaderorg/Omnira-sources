//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/sektedoujin (Apache-2.0).
const SITE: &str = "https://sektedoujin.cc";
const ORIGINS: &[&str] = &["https://sektedoujin.cc"];
const LANGUAGE: &str = "id";
const NAME: &str = "Sekte Doujin";
const ID: &str = "org.omnira.id.sektedoujin";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Sekte Doujin · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
const TRAILING_SLASH: bool = false;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_regional/bootstrap.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
