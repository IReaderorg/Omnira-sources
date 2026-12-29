//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/lorangeteam (Apache-2.0).
const SITE: &str = "https://lorangeteam.art";
const ORIGINS: &[&str] = &["https://lorangeteam.art"];
const LANGUAGE: &str = "vi";
const NAME: &str = "L'orange Team";
const ID: &str = "org.omnira.vi.lorangeteam";
const KIND: &str = "manga";
const DESCRIPTION: &str = "L'orange Team · vi manga";
const MATURE: bool = true;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
