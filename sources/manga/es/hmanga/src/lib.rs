//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/hmanga (Dto.kt, Filters.kt, HManga.kt).
#[path = "../../../../../templates/mihon_romance/publication.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.hmanga";
const NAME: &str = "HManga";
const LANGUAGE: &str = "es";
const SITE: &str = "https://hmanga.asia";
const ORIGINS: &[&str] = &["https://hmanga.asia"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from HManga.";
const MODULE: &str = "hmanga";

const CONFIG: provider::Restrictions = provider::Restrictions {
    categories: "",
    tags: "",
    classes: &[],
};

omnira_source_sdk::export_extended_source!(reader::Reader);
