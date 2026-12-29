//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/ranoa (Dto.kt, Ranoa.kt).
#[path = "../../../../../templates/mihon_romance/inline.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.ranoa";
const NAME: &str = "Ranoa";
const LANGUAGE: &str = "es";
const SITE: &str = "https://www.ranoa.lat";
const ORIGINS: &[&str] = &["https://www.ranoa.lat"];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Ranoa.";
const MODULE: &str = "ranoa";

omnira_source_sdk::export_extended_source!(reader::Reader);
