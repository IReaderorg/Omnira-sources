//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/lectormonline (Dto.kt, Filters.kt, ImageUrl.kt, MangoLibreria.kt).
#[path = "../../../../../templates/mihon_romance/inline.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.lectormonline";
const NAME: &str = "MangoLibreria";
const LANGUAGE: &str = "es";
const SITE: &str = "https://lectorfenix.com";
const ORIGINS: &[&str] = &["https://lectorfenix.com", "https://img.imolbl1.site"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from MangoLibreria.";
const MODULE: &str = "lectormonline";

omnira_source_sdk::export_extended_source!(reader::Reader);
