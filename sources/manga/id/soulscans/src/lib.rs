//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/soulscans and lib-multisrc/loneseal. See NOTICE.
const SITE: &str = "https://s2.soulscans.fit";
const ORIGINS: &[&str] = &["https://s2.soulscans.fit"];
const LANGUAGE: &str = "id";
const NAME: &str = "Soul Scans";
const ID: &str = "org.omnira.id.soulscans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Soul Scans · id manga";
const MATURE: bool = false;
const LATEST: bool = true;
const API: &str = "https://s2.soulscans.fit";
const PROFILE: &str = "soulscans";

#[path = "../../../../../templates/mihon_loneseal/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
