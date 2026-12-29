//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/shonensemanal (Dto.kt, GenreFilter.kt, ShonenSemanal.kt).
#[path = "../../../../../templates/mihon_romance/library.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.shonensemanal";
const NAME: &str = "Shonen Semanal";
const LANGUAGE: &str = "es";
const SITE: &str = "https://mangas.shonensemanal.cc";
const ORIGINS: &[&str] = &["https://mangas.shonensemanal.cc"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Shonen Semanal.";
const MODULE: &str = "shonensemanal";

omnira_source_sdk::export_extended_source!(reader::Reader);
