//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/teamlanhlung and lib-multisrc/koi. See NOTICE.
const SITE: &str = "https://lanhlungteam3.top";
const ORIGINS: &[&str] = &["https://lanhlungteam3.top"];
const LANGUAGE: &str = "vi";
const NAME: &str = "Team Lạnh Lùng";
const ID: &str = "org.omnira.vi.teamlanhlung";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Team Lạnh Lùng · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PROFILE: &str = "teamlanhlung";

#[path = "../../../../../templates/mihon_koi/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
