//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ko/wolfdotcom (Apache-2.0).
const SITE: &str = "https://wfwf567.com";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "ko";
const NAME: &str = "Wolf.com";
const ID: &str = "org.omnira.ko.wolfdotcom";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Wolf.com · ko manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
