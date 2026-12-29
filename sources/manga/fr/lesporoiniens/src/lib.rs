//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/lesporoiniens (LesPoroiniens.kt, LesPoroiniensDto.kt).
#[path = "../../../../../templates/mihon_romance/serial.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.lesporoiniens";
const NAME: &str = "Les Poroiniens";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://lesporoiniens.org";
const ORIGINS: &[&str] = &["https://lesporoiniens.org"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Les Poroiniens.";
const MODULE: &str = "lesporoiniens";

omnira_source_sdk::export_extended_source!(reader::Reader);
