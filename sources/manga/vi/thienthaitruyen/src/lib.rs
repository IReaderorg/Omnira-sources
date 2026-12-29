//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/thienthaitruyen (Apache-2.0).
const SITE: &str = "https://thienthaitruyen17.com";
const ORIGINS: &[&str] = &["https://thienthaitruyen17.com"];
const LANGUAGE: &str = "vi";
const NAME: &str = "ThienThaiTruyen";
const ID: &str = "org.omnira.vi.thienthaitruyen";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ThienThaiTruyen · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
