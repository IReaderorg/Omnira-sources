//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/es/ritto. See NOTICE.
const ID: &str = "org.omnira.es.ritto";
const NAME: &str = "Ritto";
const LANGUAGE: &str = "es";
const SITE: &str = "https://ritto.cc";
const ORIGINS: &[&str] = &["https://ritto.cc"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Ritto.";

#[path = "../../../../../templates/mihon_es_pt_it/public.rs"]
pub mod navigation;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

omnira_source_sdk::export_extended_source!(reader::Reader);
