//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/floresscans and lib-multisrc/golgebahcesi. See NOTICE.
const SITE: &str = "https://floresscans.com";
const ORIGINS: &[&str] = &["https://floresscans.com", "https://api.floresscans.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Flores Scans";
const ID: &str = "org.omnira.tr.floresscans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Flores Scans · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const API: &str = "https://api.floresscans.com";

#[path = "../../../../../templates/mihon_golgebahcesi/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
