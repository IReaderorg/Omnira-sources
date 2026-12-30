//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/dxdfansub and lib-multisrc/golgebahcesi. See NOTICE.
const SITE: &str = "https://dxdfansub.com";
const ORIGINS: &[&str] = &["https://dxdfansub.com", "https://api.dxdfansub.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "DxD Fansub";
const ID: &str = "org.omnira.tr.dxdfansub";
const KIND: &str = "manga";
const DESCRIPTION: &str = "DxD Fansub · tr manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API: &str = "https://api.dxdfansub.com";

#[path = "../../../../../templates/mihon_golgebahcesi/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
