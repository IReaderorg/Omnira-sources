//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/gcomics (Filters.kt, Gcomics.kt).
#[path = "../../../../../templates/mihon_regional/reader.rs"]
mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;
mod provider;

const ID: &str = "org.omnira.es.gcomics";
const NAME: &str = "Gcomics";
const LANGUAGE: &str = "es";
const SITE: &str = "https://gcomics.online";
const ORIGINS: &[&str] = &["https://gcomics.online"];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Gcomics.";
const MODULE: &str = "gcomics";

omnira_source_sdk::export_extended_source!(reader::Reader);
