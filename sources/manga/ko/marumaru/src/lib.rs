//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ko/marumaru (Apache-2.0).
const SITE: &str = "https://marumaru112.com";
const ORIGINS: &[&str] = &[
    "https://marumaru112.com",
    "https://api.storagewebtoon.store",
];
const LANGUAGE: &str = "ko";
const NAME: &str = "마루마루";
const ID: &str = "org.omnira.ko.marumaru";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "마루마루 · ko manhwa";
const MATURE: bool = true;
const LATEST: bool = true;
const READER_API: &str = "https://api.storagewebtoon.store/api/v1/reader/A2";

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
