//! Keiyoushi src/en/atsumaru. See NOTICE.
const SITE: &str = "https://atsu.moe";
const ORIGINS: &[&str] = &[SITE, "https://cdn.atsu.moe"];
const LANGUAGE: &str = "en";
const NAME: &str = "Atsumaru";
const ID: &str = "org.omnira.en.atsumaru";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Atsumaru. Public comics with author and translation credits.";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Options>);
