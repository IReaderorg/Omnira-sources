//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/ichijou (Dto.kt, Filters.kt, Ichijou.kt).
#[path = "../../../../../templates/mihon_regional/reader.rs"]
mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;
mod provider;

const ID: &str = "org.omnira.es.ichijou";
const NAME: &str = "Ichijou Translations";
const LANGUAGE: &str = "es";
const SITE: &str = "https://ichijoutranslations.com";
const ORIGINS: &[&str] = &["https://ichijoutranslations.com", "https://api.ichijoutranslations.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Ichijou Translations.";
const MODULE: &str = "ichijou";

omnira_source_sdk::export_extended_source!(reader::Reader);
