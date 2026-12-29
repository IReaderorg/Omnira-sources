//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/uk/hentaiukr (Apache-2.0).
const SITE: &str = "https://hentaiukr.com";
const ORIGINS: &[&str] = &["https://hentaiukr.com"];
const LANGUAGE: &str = "uk";
const NAME: &str = "HentaiUkr";
const ID: &str = "org.omnira.uk.hentaiukr";
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiUkr · uk manga";
const MATURE: bool = true;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
