//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/mycomic (Apache-2.0).
const SITE: &str = "https://mycomic.com";
const ORIGINS: &[&str] = &["https://mycomic.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "MyComic";
const ID: &str = "org.omnira.zh.mycomic";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "MyComic · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Preferences>);
