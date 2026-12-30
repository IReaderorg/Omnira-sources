//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/yuriisland (Dto.kt, Filters.kt, YuriIsland.kt).
#[path = "../../../../../templates/mihon_es_pt_it/public.rs"]
pub mod navigation;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.yuriisland";
const NAME: &str = "YuriIsland";
const LANGUAGE: &str = "es";
const SITE: &str = "https://yuri-island.com";
const ORIGINS: &[&str] = &["https://yuri-island.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from YuriIsland.";
omnira_source_sdk::export_extended_source!(reader::Reader);
