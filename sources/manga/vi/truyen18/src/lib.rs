//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/truyen18 (Apache-2.0).
const SITE: &str = "https://truyen18.co";
const ORIGINS: &[&str] = &["https://truyen18.co"];
const LANGUAGE: &str = "vi";
const NAME: &str = "Truyen18";
const ID: &str = "org.omnira.vi.truyen18";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Truyen18 · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
