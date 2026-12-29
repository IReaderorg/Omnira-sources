//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ko/pandatoons (Apache-2.0).
const SITE: &str = "https://pandatoons.com";
const ORIGINS: &[&str] = &["https://pandatoons.com"];
const LANGUAGE: &str = "ko";
const NAME: &str = "PandaToons";
const ID: &str = "org.omnira.ko.pandatoons";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "PandaToons · ko manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
