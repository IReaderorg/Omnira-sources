//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ko/newtoon (Apache-2.0).
const SITE: &str = "https://newtoon336.asia";
const ORIGINS: &[&str] = &["https://newtoon336.asia"];
const LANGUAGE: &str = "ko";
const NAME: &str = "뉴툰 (unoriginal)";
const ID: &str = "org.omnira.ko.newtoon";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "뉴툰 (unoriginal) · ko manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
