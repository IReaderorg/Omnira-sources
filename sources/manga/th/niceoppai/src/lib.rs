//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/niceoppai (Apache-2.0).
const SITE: &str = "https://www.niceoppai.net";
const ORIGINS: &[&str] = &["https://www.niceoppai.net"];
const LANGUAGE: &str = "th";
const NAME: &str = "Niceoppai";
const ID: &str = "org.omnira.th.niceoppai";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Niceoppai · th manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
