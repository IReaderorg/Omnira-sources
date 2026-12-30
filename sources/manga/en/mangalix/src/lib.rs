//! Keiyoushi src/en/mangalix. See NOTICE.
const SITE: &str = "https://mangalix.com";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "en";
const NAME: &str = "MangaLix";
const ID: &str = "org.omnira.en.mangalix";
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "MangaLix. Search the public comic index and review each external image origin.";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<()>);
