//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/animexnovel (AnimeXNovel.kt, Dto.kt).
#[path = "../../../../../templates/mihon_romance/wordpress.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.animexnovel";
const NAME: &str = "AnimeXNovel";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://www.animexnovel.com";
const ORIGINS: &[&str] = &["https://www.animexnovel.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from AnimeXNovel.";
const MODULE: &str = "animexnovel";

omnira_source_sdk::export_extended_source!(reader::Reader);
