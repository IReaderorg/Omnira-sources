//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/hattorimanga (Apache-2.0).
const SITE: &str = "https://hattorimanga.net";
const ORIGINS: &[&str] = &["https://hattorimanga.net"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Hattori Manga";
const ID: &str = "org.omnira.tr.hattorimanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hattori Manga · tr manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
