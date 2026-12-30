//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/mangaonline (MangaOnline.kt).
#[path = "../../../../../templates/mihon_es_pt_it/public.rs"]
pub mod navigation;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.mangaonline";
const NAME: &str = "Manga Online";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://mangabr.blog";
const ORIGINS: &[&str] = &["https://mangabr.blog"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Manga Online.";
omnira_source_sdk::export_extended_source!(reader::Reader);
