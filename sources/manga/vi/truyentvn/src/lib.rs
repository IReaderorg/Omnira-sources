//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/truyentvn (Apache-2.0).
const SITE: &str = "https://truyentvn.net";
const ORIGINS: &[&str] = &["https://truyentvn.net"];
const LANGUAGE: &str = "vi";
const NAME: &str = "TruyenTVN";
const ID: &str = "org.omnira.vi.truyentvn";
const KIND: &str = "manga";
const DESCRIPTION: &str = "TruyenTVN · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
