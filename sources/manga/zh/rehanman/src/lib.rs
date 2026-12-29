//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/rehanman (Apache-2.0).
const SITE: &str = "https://rehanman.com";
const ORIGINS: &[&str] = &[
    "https://rehanman.com",
    "https://api.rehanman.com",
    "https://img.rehanman.com",
];
const LANGUAGE: &str = "zh";
const NAME: &str = "Rehanman";
const ID: &str = "org.omnira.zh.rehanman";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Rehanman · zh manhwa";
const MATURE: bool = true;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
