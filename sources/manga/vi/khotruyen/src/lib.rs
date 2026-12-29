//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/khotruyen (Apache-2.0).
const SITE: &str = "https://khotruyen.site";
const ORIGINS: &[&str] = &["https://khotruyen.site", "https://api.khotruyen.site"];
const LANGUAGE: &str = "vi";
const NAME: &str = "KhoTruyen";
const ID: &str = "org.omnira.vi.khotruyen";
const KIND: &str = "manga";
const DESCRIPTION: &str = "KhoTruyen · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Preferences>);
