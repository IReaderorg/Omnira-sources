//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/hentaivnx (Apache-2.0).
const SITE: &str = "https://www.hentaivnx.com";
const ORIGINS: &[&str] = &["https://www.hentaivnx.com"];
const LANGUAGE: &str = "vi";
const NAME: &str = "HentaiVNx";
const ID: &str = "org.omnira.vi.hentaivnx";
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiVNx · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
