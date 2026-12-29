//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/mangamx (Filters.kt, MangaOni.kt).
#[path = "../../../../../templates/mihon_regional/reader.rs"]
mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;
mod provider;

const ID: &str = "org.omnira.es.mangamx";
const NAME: &str = "MangaOni";
const LANGUAGE: &str = "es";
const SITE: &str = "https://manga-oni.com";
const ORIGINS: &[&str] = &["https://manga-oni.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from MangaOni.";
const MODULE: &str = "mangamx";

omnira_source_sdk::export_extended_source!(reader::Reader);
