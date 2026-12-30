//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ko/toon11 (Apache-2.0).
const SITE: &str = "https://www.11toon.com";
const ORIGINS: &[&str] = &["https://www.11toon.com"];
const LANGUAGE: &str = "ko";
const NAME: &str = "11toon";
const ID: &str = "org.omnira.ko.toon11";
const KIND: &str = "manga";
const DESCRIPTION: &str = "11toon · ko manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Series>);
