//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ko/navercomic (Apache-2.0).
const SITE: &str = "https://comic.naver.com";
const ORIGINS: &[&str] = &["https://comic.naver.com", "https://m.comic.naver.com"];
const LANGUAGE: &str = "ko";
const NAME: &str = "Naver Comic";
const ID: &str = "org.omnira.ko.navercomic";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Naver Comic · ko manhwa";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
