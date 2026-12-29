//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/mangaorigin (Dto.kt, Filters.kt, MangaOrigin.kt).
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.mangaorigin";
const NAME: &str = "Manga Origin";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://teammangaorigin.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://teammangaorigin.blogspot.com",
    "https://mangaoriginread.blogspot.com",
];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Manga Origin.";

omnira_source_sdk::export_extended_source!(reader::Reader);
