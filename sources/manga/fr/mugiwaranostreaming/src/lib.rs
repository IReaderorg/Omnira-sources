//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/mugiwaranostreaming (Dto.kt, Filters.kt, MugiwaraNoStreaming.kt).
#[path = "../../../../../templates/mihon_regional/reader.rs"]
mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;
mod provider;

const ID: &str = "org.omnira.fr.mugiwaranostreaming";
const NAME: &str = "Mugiwara-no Streaming";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://www.mugiwara-no-streaming.com";
const ORIGINS: &[&str] = &["https://www.mugiwara-no-streaming.com", "https://scans.mugiwara-no-streaming.com", "https://static.mugiwara-no-streaming.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Mugiwara-no Streaming.";
const MODULE: &str = "mugiwaranostreaming";

omnira_source_sdk::export_extended_source!(reader::Reader);
