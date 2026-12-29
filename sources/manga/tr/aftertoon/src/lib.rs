//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/aftertoon (Apache-2.0).
const SITE: &str = "https://aftertoon.com";
const ORIGINS: &[&str] = &["https://aftertoon.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "AfterToon";
const ID: &str = "org.omnira.tr.aftertoon";
const KIND: &str = "manga";
const DESCRIPTION: &str = "AfterToon · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next.rs"]
pub mod next;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
