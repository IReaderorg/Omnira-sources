//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/it/pelateam (PelaTeam.kt).

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.it.pelateam";
const NAME: &str = "PelaTeam";
const LANGUAGE: &str = "it";
const SITE: &str = "https://pelateam.org";
const ORIGINS: &[&str] = &["https://pelateam.org"];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from PelaTeam.";
omnira_source_sdk::export_extended_source!(reader::Reader);
