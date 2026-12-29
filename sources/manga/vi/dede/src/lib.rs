//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/dede (Apache-2.0).
const SITE: &str = "https://www.dede.city";
const ORIGINS: &[&str] = &["https://www.dede.city"];
const LANGUAGE: &str = "vi";
const NAME: &str = "DeDe";
const ID: &str = "org.omnira.vi.dede";
const KIND: &str = "manga";
const DESCRIPTION: &str = "DeDe · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
