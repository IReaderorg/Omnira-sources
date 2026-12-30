//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/ainzscansid and lib-multisrc/loneseal. See NOTICE.
const SITE: &str = "https://v1.ainzscans.uk";
const ORIGINS: &[&str] = &["https://v1.ainzscans.uk"];
const LANGUAGE: &str = "id";
const NAME: &str = "Ainz Scans";
const ID: &str = "org.omnira.id.ainzscansid";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Ainz Scans · id manga";
const MATURE: bool = false;
const LATEST: bool = true;
const API: &str = "https://v1.ainzscans.uk";
const PROFILE: &str = "ainzscansid";

#[path = "../../../../../templates/mihon_loneseal/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
