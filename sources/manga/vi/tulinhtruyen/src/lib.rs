//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/tulinhtruyen (Apache-2.0).
const SITE: &str = "https://api.tulinh.workers.dev";
const ORIGINS: &[&str] = &["https://api.tulinh.workers.dev"];
const LANGUAGE: &str = "vi";
const NAME: &str = "TuLinhTruyen";
const ID: &str = "org.omnira.vi.tulinhtruyen";
const KIND: &str = "manga";
const DESCRIPTION: &str = "TuLinhTruyen · vi manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Preferences>);
