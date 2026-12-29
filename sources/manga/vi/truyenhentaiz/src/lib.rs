//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/truyenhentaiz (Apache-2.0).
const SITE: &str = "https://truyenhentaiz.net";
const ORIGINS: &[&str] = &["https://truyenhentaiz.net"];
const LANGUAGE: &str = "vi";
const NAME: &str = "TruyenHentaiz";
const ID: &str = "org.omnira.vi.truyenhentaiz";
const KIND: &str = "manga";
const DESCRIPTION: &str = "TruyenHentaiz · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
