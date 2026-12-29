//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/fastscan (Apache-2.0).
const SITE: &str = "https://fastscan.org";
const ORIGINS: &[&str] = &["https://fastscan.org"];
const LANGUAGE: &str = "vi";
const NAME: &str = "FastScan";
const ID: &str = "org.omnira.vi.fastscan";
const KIND: &str = "manga";
const DESCRIPTION: &str = "FastScan · vi manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
