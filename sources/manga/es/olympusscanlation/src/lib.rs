//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/olympusscanlation (Dto.kt, Filters.kt, OlympusScanlation.kt).
#[path = "../../../../../templates/mihon_regional/reader.rs"]
mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;
#[path = "../../../../../templates/mihon_romance/iberia.rs"]
mod provider;

const ID: &str = "org.omnira.es.olympusscanlation";
const NAME: &str = "Olympus Scanlation";
const LANGUAGE: &str = "es";
const SITE: &str = "https://olympusxyz.com";
const ORIGINS: &[&str] = &["https://olympusxyz.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Olympus Scanlation.";
const MODULE: &str = "olympusscanlation";



omnira_source_sdk::export_extended_source!(reader::Reader);
