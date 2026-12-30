//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/ariverse (Apache-2.0).
const SITE: &str = "https://arigl.xyz";
const API: &str = "https://be.arigl.xyz";
const CDN: &str = "https://img.arigl.xyz";
const ORIGINS: &[&str] = &[SITE, API, CDN];
const LANGUAGE: &str = "vi";
const NAME: &str = "Ariverse";
const ID: &str = "org.omnira.vi.ariverse";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Ariverse · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
