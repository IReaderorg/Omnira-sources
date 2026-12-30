//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/mangamori (Apache-2.0).
const SITE: &str = "https://mangamori.dev";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "vi";
const NAME: &str = "MangaMori";
const ID: &str = "org.omnira.vi.mangamori";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaMori · vi manga";
const MATURE: bool = false;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
