//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/ungtycomics (Apache-2.0).
const SITE: &str = "https://ungtycomics.net";
const ORIGINS: &[&str] = &["https://ungtycomics.net"];
const LANGUAGE: &str = "vi";
const NAME: &str = "Ưng Tỷ Comics";
const ID: &str = "org.omnira.vi.ungtycomics";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Ưng Tỷ Comics · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
