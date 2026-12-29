//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/thrivemoe (Apache-2.0).
const SITE: &str = "https://thrive.moe";
const ORIGINS: &[&str] = &["https://thrive.moe", "https://cdn.thrive.moe"];
const LANGUAGE: &str = "id";
const NAME: &str = "Thrive.moe";
const ID: &str = "org.omnira.id.thrivemoe";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Thrive.moe · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
