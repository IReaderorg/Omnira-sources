//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/mangatime (Dto.kt, MangaTime.kt).
#[path = "../../../../../templates/mihon_regional/reader.rs"]
mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;
mod provider;

const ID: &str = "org.omnira.ar.mangatime";
const NAME: &str = "MangaTime";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://mangatime.org";
const ORIGINS: &[&str] = &["https://mangatime.org"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from MangaTime.";
const MODULE: &str = "mangatime";

omnira_source_sdk::export_extended_source!(reader::Reader);
