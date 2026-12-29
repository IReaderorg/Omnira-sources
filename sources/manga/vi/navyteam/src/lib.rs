//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/navyteam (Apache-2.0).
const SITE: &str = "https://navyteams.com";
const ORIGINS: &[&str] = &["https://navyteams.com"];
const LANGUAGE: &str = "vi";
const NAME: &str = "NavyTeam";
const ID: &str = "org.omnira.vi.navyteam";
const KIND: &str = "manga";
const DESCRIPTION: &str = "NavyTeam · vi manga";
const MATURE: bool = true;
const LATEST: bool = false;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
