//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/doujinb (Apache-2.0).
const SITE: &str = "https://doujinb.com";
const ORIGINS: &[&str] = &["https://doujinb.com"];
const LANGUAGE: &str = "th";
const NAME: &str = "DoujinB";
const ID: &str = "org.omnira.th.doujinb";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "DoujinB · th manhwa";
const MATURE: bool = true;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
