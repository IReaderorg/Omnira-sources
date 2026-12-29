//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/animesama (AnimeSama.kt, Filters.kt).
#[path = "../../../../../templates/mihon_regional/reader.rs"]
mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;
mod provider;

const ID: &str = "org.omnira.fr.animesama";
const NAME: &str = "AnimeSama";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://anime-sama.tv";
const ORIGINS: &[&str] = &["https://anime-sama.tv"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from AnimeSama.";
const MODULE: &str = "animesama";

omnira_source_sdk::export_extended_source!(reader::Reader);
