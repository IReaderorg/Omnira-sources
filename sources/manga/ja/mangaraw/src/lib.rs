//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/mangaraw (Apache-2.0).
const SITE: &str = "https://mangaraw.co.uk";
const ORIGINS: &[&str] = &["https://mangaraw.co.uk", "https://api.mangarw.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "MangaRaw";
const ID: &str = "org.omnira.ja.mangaraw";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaRaw · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
