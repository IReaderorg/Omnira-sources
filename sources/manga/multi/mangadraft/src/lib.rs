//! Keiyoushi src/all/mangadraft, adapted to the regional reader. See NOTICE.
const SITE: &str = "https://www.mangadraft.com";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "multi";
const NAME: &str = "MangaDraft";
const ID: &str = "org.omnira.multi.mangadraft";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaDraft. Public comics and illustrated series.";
const MATURE: bool = false;
const LATEST: bool = true;

mod filters;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<()>);
