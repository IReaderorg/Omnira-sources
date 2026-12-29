//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/mangaplexe (Dto.kt, Filters.kt, Mangaplexe.kt).
#[path = "../../../../../templates/mihon_romance/wordpress.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.mangaplexe";
const NAME: &str = "Mangaplexe";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://www.mangaplexe.com";
const ORIGINS: &[&str] = &["https://www.mangaplexe.com"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Mangaplexe.";
const MODULE: &str = "mangaplexe";

omnira_source_sdk::export_extended_source!(reader::Reader);
