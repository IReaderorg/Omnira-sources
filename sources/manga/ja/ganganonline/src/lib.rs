//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/ganganonline (Apache-2.0).
const SITE: &str = "https://www.ganganonline.com";
const ORIGINS: &[&str] = &["https://www.ganganonline.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Gangan Online";
const ID: &str = "org.omnira.ja.ganganonline";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Gangan Online · ja manga";
const MATURE: bool = false;
const LATEST: bool = false;
#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
