//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/scanr (ScanR.kt, ScanRDto.kt, ScanRFilters.kt).
#[path = "../../../../../templates/mihon_regional/reader.rs"]
mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;
#[path = "../../../../../templates/mihon_romance/serial.rs"]
mod provider;

const ID: &str = "org.omnira.fr.scanr";
const NAME: &str = "ScanR";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://teamscanr.fr";
const ORIGINS: &[&str] = &["https://teamscanr.fr", "https://cdn.teamscanr.fr", "https://img.teamscanr.fr", "https://cubari.moe"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from ScanR.";
const MODULE: &str = "scanr";



omnira_source_sdk::export_extended_source!(reader::Reader);
