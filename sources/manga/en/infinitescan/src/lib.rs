//! Keiyoushi src/en/infinitescan. See NOTICE.
const SITE: &str = "https://www.infinite-scan.com";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "en";
const NAME: &str = "Infinite-Scan";
const ID: &str = "org.omnira.en.infinitescan";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Infinite-Scan. Public series with chapter-specific image host review.";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<()>);
