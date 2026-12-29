//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/celestialmoon (CelestialMoon.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/library.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.celestialmoon";
const NAME: &str = "Celestial Moon";
const LANGUAGE: &str = "es";
const SITE: &str = "https://lecturacelestialmoon.site";
const ORIGINS: &[&str] = &["https://lecturacelestialmoon.site"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Celestial Moon.";
const MODULE: &str = "celestialmoon";

omnira_source_sdk::export_extended_source!(reader::Reader);
