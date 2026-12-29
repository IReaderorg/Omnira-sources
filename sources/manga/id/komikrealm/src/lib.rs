//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/komikrealm (Apache-2.0).
const SITE: &str = "https://komikrealm.org";
const ORIGINS: &[&str] = &["https://komikrealm.org", "https://imgkomik.xyz", "https://cdn.imgkomik.xyz", "https://manhwature.com"];
const LANGUAGE: &str = "id";
const NAME: &str = "KomikRealm";
const ID: &str = "org.omnira.id.komikrealm";
const KIND: &str = "manga";
const DESCRIPTION: &str = "KomikRealm · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_qwikkomik/table.rs"]
mod table;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
