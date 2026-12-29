//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/thegioitruyen (Apache-2.0).
const SITE: &str = "https://thegioitruyen.vn";
const ORIGINS: &[&str] = &["https://thegioitruyen.vn"];
const LANGUAGE: &str = "vi";
const NAME: &str = "TheGioiTruyen";
const ID: &str = "org.omnira.vi.thegioitruyen";
const KIND: &str = "manga";
const DESCRIPTION: &str = "TheGioiTruyen · vi manga";
const MATURE: bool = false;
const LATEST: bool = false;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
