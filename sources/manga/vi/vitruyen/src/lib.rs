//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/vitruyen (Apache-2.0).
const SITE: &str = "https://vitruyen1.com";
const API: &str = "https://api.vitruyen1.com";
const ORIGINS: &[&str] = &[SITE, API];
const LANGUAGE: &str = "vi";
const NAME: &str = "ViTruyen";
const ID: &str = "org.omnira.vi.vitruyen";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ViTruyen · vi manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
