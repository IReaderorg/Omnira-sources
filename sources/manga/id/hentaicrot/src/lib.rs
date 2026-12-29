//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/hentaicrot and lib-multisrc/oceanwp (Apache-2.0).
const SITE: &str = "https://hentaicrot.com";
const ORIGINS: &[&str] = &["https://hentaicrot.com"];
const LANGUAGE: &str = "id";
const NAME: &str = "Hentai Crot";
const ID: &str = "org.omnira.id.hentaicrot";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hentai Crot · id manga";
const MATURE: bool = true;
const LATEST: bool = false;
const TAGS: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_oceanwp/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
