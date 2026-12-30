//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ko/nameetoon (Apache-2.0).
const SITE: &str = "https://namee134.asia";
const ORIGINS: &[&str] = &[
    "https://namee134.asia",
    "https://mtoon174.asia",
    "https://foc145.asia",
];
const LANGUAGE: &str = "ko";
const NAME: &str = "나미툰";
const ID: &str = "org.omnira.ko.nameetoon";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "나미툰 · ko manhwa";
const MATURE: bool = true;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Front>);
