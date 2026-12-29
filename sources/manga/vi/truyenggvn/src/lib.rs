//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/truyenggvn (Apache-2.0).
const SITE: &str = "https://truyenggvn.com";
const ORIGINS: &[&str] = &["https://truyenggvn.com"];
const LANGUAGE: &str = "vi";
const NAME: &str = "TruyenGGVN";
const ID: &str = "org.omnira.vi.truyenggvn";
const KIND: &str = "manga";
const DESCRIPTION: &str = "TruyenGGVN · vi manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
