//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/inmanga (Dto.kt, InManga.kt).
#[path = "../../../../../templates/mihon_regional/reader.rs"]
mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;
mod provider;

const ID: &str = "org.omnira.es.inmanga";
const NAME: &str = "InManga";
const LANGUAGE: &str = "es";
const SITE: &str = "https://inmanga.com";
const ORIGINS: &[&str] = &["https://inmanga.com", "https://cdn1.intomanga.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from InManga.";
const MODULE: &str = "inmanga";

omnira_source_sdk::export_extended_source!(reader::Reader);
