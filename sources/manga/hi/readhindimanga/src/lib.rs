//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/hi/readhindimanga (Apache-2.0).
const SITE: &str = "https://readhindimanga.app";
const ORIGINS: &[&str] = &["https://readhindimanga.app"];
const LANGUAGE: &str = "hi";
const NAME: &str = "Read Hindi Manga";
const ID: &str = "org.omnira.hi.readhindimanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Hindi Manga · hi manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_es_pt_it/public.rs"]
pub mod access;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

omnira_source_sdk::export_extended_source!(reader::Reader);
