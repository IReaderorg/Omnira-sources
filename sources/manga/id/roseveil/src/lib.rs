//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/roseveil and lib-multisrc/loneseal. See NOTICE.
const SITE: &str = "https://roseveil.my.id";
const ORIGINS: &[&str] = &["https://roseveil.my.id", "https://api.roseveil.my.id"];
const LANGUAGE: &str = "id";
const NAME: &str = "Roseveil";
const ID: &str = "org.omnira.id.roseveil";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Roseveil · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API: &str = "https://api.roseveil.my.id";
const PROFILE: &str = "roseveil";

#[path = "../../../../../templates/mihon_loneseal/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
