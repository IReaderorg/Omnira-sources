//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/pornhwapro and lib-multisrc/qwikkomik (Apache-2.0).
const SITE: &str = "https://pornhwa.pro";
const ORIGINS: &[&str] = &["https://pornhwa.pro", "https://cdn.manhwature.com"];
const LANGUAGE: &str = "en";
const NAME: &str = "Pornhwa.pro";
const ID: &str = "org.omnira.en.pornhwapro";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Pornhwa.pro · en manhwa";
const MATURE: bool = true;
const LATEST: bool = true;
const TYPES: &[&str] = &["Manga", "Manhwa", "Doujinshi", "Artist CG"];
const LIST: &str = "manhwa-list";
const SINGLE_ROUTE: bool = true;
const STATUSES: &[(&str, &str)] = &[("All", ""),];

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_qwikkomik/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
