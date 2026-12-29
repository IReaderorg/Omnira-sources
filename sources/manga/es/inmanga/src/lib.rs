//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/inmanga (Dto.kt, InManga.kt).
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.inmanga";
const NAME: &str = "InManga";
const LANGUAGE: &str = "es";
const SITE: &str = "https://inmanga.com";
const ORIGINS: &[&str] = &["https://inmanga.com", "https://cdn1.intomanga.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from InManga.";

omnira_source_sdk::export_extended_source!(reader::Reader);
