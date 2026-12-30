//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/golgebahcesi and lib-multisrc/golgebahcesi. See NOTICE.
const SITE: &str = "https://golgebahcesi.com";
const ORIGINS: &[&str] = &["https://golgebahcesi.com", "https://api.golgebahcesi.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Gölge Bahçesi";
const ID: &str = "org.omnira.tr.golgebahcesi";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Gölge Bahçesi · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const API: &str = "https://api.golgebahcesi.com";

#[path = "../../../../../templates/mihon_golgebahcesi/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
