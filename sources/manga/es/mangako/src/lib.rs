//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/mangako (Dto.kt, Filters.kt, MangaKo.kt).
#[path = "../../../../../templates/mihon_romance/submission.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.mangako";
const NAME: &str = "MangaKo";
const LANGUAGE: &str = "es";
const SITE: &str = "https://mangako.xyz";
const ORIGINS: &[&str] = &["https://mangako.xyz", "https://api.mangako.xyz"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from MangaKo.";
const MODULE: &str = "mangako";

omnira_source_sdk::export_extended_source!(reader::Reader);
