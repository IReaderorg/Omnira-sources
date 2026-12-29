//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/heavenmanga (Dto.kt, Filters.kt, HeavenManga.kt).
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.heavenmanga";
const NAME: &str = "HeavenManga";
const LANGUAGE: &str = "es";
const SITE: &str = "https://heavenmanga.com";
const ORIGINS: &[&str] = &["https://heavenmanga.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from HeavenManga.";

omnira_source_sdk::export_extended_source!(reader::Reader);
