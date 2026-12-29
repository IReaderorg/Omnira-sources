//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/akaitomangas (AkaitoMangas.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/inline.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.akaitomangas";
const NAME: &str = "Akaito Mangás";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://akaitomangas.com";
const ORIGINS: &[&str] = &["https://akaitomangas.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Akaito Mangás.";
const MODULE: &str = "akaitomangas";

omnira_source_sdk::export_extended_source!(reader::Reader);
