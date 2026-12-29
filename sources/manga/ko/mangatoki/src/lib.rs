//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ko/mangatoki (Apache-2.0).
const SITE: &str = "https://mg.mangatoki2.com";
const ORIGINS: &[&str] = &["https://mg.mangatoki2.com", "https://img.mangatoki2.com"];
const LANGUAGE: &str = "ko";
const NAME: &str = "망가토끼";
const ID: &str = "org.omnira.ko.mangatoki";
const KIND: &str = "manga";
const DESCRIPTION: &str = "망가토끼 · ko manga";
const MATURE: bool = true;
const LATEST: bool = true;
const IMAGE_SITE: &str = "https://img.mangatoki2.com";

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
