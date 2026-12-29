//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/aerotoon (Apache-2.0).
const SITE: &str = "https://aerotoon.vercel.app";
const ORIGINS: &[&str] = &["https://aerotoon.vercel.app"];
const LANGUAGE: &str = "tr";
const NAME: &str = "AeroToon";
const ID: &str = "org.omnira.tr.aerotoon";
const KIND: &str = "manga";
const DESCRIPTION: &str = "AeroToon · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/turkish.rs"]
mod series;
const AERO: bool = true;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
