//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/bacakomikpics (Apache-2.0).
const SITE: &str = "https://bacakomik.pics";
const ORIGINS: &[&str] = &["https://bacakomik.pics"];
const LANGUAGE: &str = "id";
const NAME: &str = "BacaKomik.pics";
const ID: &str = "org.omnira.id.bacakomikpics";
const KIND: &str = "manga";
const DESCRIPTION: &str = "BacaKomik.pics · id manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
