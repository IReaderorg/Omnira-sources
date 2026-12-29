//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/nettruyenzz (Apache-2.0).
const SITE: &str = "https://nettruyen.com.co";
const ORIGINS: &[&str] = &["https://nettruyen.com.co"];
const LANGUAGE: &str = "vi";
const NAME: &str = "NetTruyenZZ (unoriginal)";
const ID: &str = "org.omnira.vi.nettruyenzz";
const KIND: &str = "manga";
const DESCRIPTION: &str = "NetTruyenZZ (unoriginal) · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
