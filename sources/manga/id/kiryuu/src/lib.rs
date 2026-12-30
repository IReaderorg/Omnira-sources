//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/kiryuu and lib-multisrc/natsuid (Apache-2.0).
const SITE: &str = "https://v8.kiryuu.to";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "id";
const NAME: &str = "Kiryuu";
const ID: &str = "org.omnira.id.kiryuu";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Kiryuu · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
const FIRST_PAGE_OVERRIDE: bool = true;

#[path = "../../../../../templates/mihon_natsuid/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
