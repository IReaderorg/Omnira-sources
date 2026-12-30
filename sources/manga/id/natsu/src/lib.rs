//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/natsu and lib-multisrc/natsuid (Apache-2.0).
const SITE: &str = "https://natsu.one";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "id";
const NAME: &str = "Natsu";
const ID: &str = "org.omnira.id.natsu";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Natsu · id manga";
const MATURE: bool = false;
const LATEST: bool = true;
const FIRST_PAGE_OVERRIDE: bool = false;

#[path = "../../../../../templates/mihon_natsuid/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
