//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/animy (Animy.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_es_pt_it/public.rs"]
pub mod navigation;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.animy";
const NAME: &str = "Animy";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://animy.net";
const ORIGINS: &[&str] = &["https://animy.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Animy.";
omnira_source_sdk::export_extended_source!(reader::Reader);
