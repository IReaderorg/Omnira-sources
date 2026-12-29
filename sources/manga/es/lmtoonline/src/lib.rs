//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/lmtoonline (Dto.kt, Filters.kt, NanaseProject.kt).
#[path = "../../../../../templates/mihon_romance/inline.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.lmtoonline";
const NAME: &str = "Nanase Project";
const LANGUAGE: &str = "es";
const SITE: &str = "https://nanaseproject.com";
const ORIGINS: &[&str] = &["https://nanaseproject.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Nanase Project.";
const MODULE: &str = "lmtoonline";

omnira_source_sdk::export_extended_source!(reader::Reader);
