//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/dreamteamsscans and lib-multisrc/loneseal. See NOTICE.
const SITE: &str = "https://dreamteams.ink";
const ORIGINS: &[&str] = &["https://dreamteams.ink", "https://api.dreamteams.ink"];
const LANGUAGE: &str = "id";
const NAME: &str = "DreamTeams Scans";
const ID: &str = "org.omnira.id.dreamteamsscans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "DreamTeams Scans · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API: &str = "https://api.dreamteams.ink";
const PROFILE: &str = "dreamteamsscans";

#[path = "../../../../../templates/mihon_loneseal/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
