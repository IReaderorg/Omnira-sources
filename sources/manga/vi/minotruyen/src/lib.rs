//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/minotruyen (Apache-2.0).
const SITE: &str = "https://minotruyenv5.xyz";
const ORIGINS: &[&str] = &[SITE, API];
const LANGUAGE: &str = "vi";
const NAME: &str = "MinoTruyen";
const ID: &str = "org.omnira.vi.minotruyen";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MinoTruyen · vi manga";
const MATURE: bool = true;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
const API: &str = "https://api.cloudkk-v1.xyz";

omnira_source_sdk::export_extended_source!(reader::Reader);
