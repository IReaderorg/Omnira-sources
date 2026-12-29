//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ko/manakor (Apache-2.0).
const SITE: &str = "https://012.manakor.com";
const ORIGINS: &[&str] = &["https://012.manakor.com"];
const LANGUAGE: &str = "ko";
const NAME: &str = "마나코";
const ID: &str = "org.omnira.ko.manakor";
const KIND: &str = "manga";
const DESCRIPTION: &str = "마나코 · ko manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
