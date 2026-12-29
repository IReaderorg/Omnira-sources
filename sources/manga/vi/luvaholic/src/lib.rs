//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/luvaholic (Apache-2.0).
const SITE: &str = "https://luvaholic.website";
const ORIGINS: &[&str] = &["https://luvaholic.website"];
const LANGUAGE: &str = "vi";
const NAME: &str = "Luvaholic";
const ID: &str = "org.omnira.vi.luvaholic";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Luvaholic · vi manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
