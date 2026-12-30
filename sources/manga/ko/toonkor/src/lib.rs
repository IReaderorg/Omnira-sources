//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ko/toonkor (Apache-2.0).
const SITE: &str = "https://019.toonkor.net";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "ko";
const NAME: &str = "Toonkor";
const ID: &str = "org.omnira.ko.toonkor";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Toonkor · ko manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_regional/text64.rs"]
mod text64;

omnira_source_sdk::export_extended_source!(reader::Reader);
