//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/lanortrad (Dto.kt, LanorTrad.kt).
#[path = "../../../../../templates/mihon_romance/library.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.lanortrad";
const NAME: &str = "LanorTrad";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://lanortrad.com";
const ORIGINS: &[&str] = &["https://lanortrad.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from LanorTrad.";
const MODULE: &str = "lanortrad";

omnira_source_sdk::export_extended_source!(reader::Reader);
