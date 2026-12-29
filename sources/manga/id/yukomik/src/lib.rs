//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/yukomik and lib-multisrc/qwikkomik (Apache-2.0).
const SITE: &str = "https://v1.yukomik.com";
const ORIGINS: &[&str] = &["https://v1.yukomik.com", "https://cdn.imgkomik.xyz"];
const LANGUAGE: &str = "id";
const NAME: &str = "YuKomik";
const ID: &str = "org.omnira.id.yukomik";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "YuKomik · id manhwa";
const MATURE: bool = true;
const LATEST: bool = true;
const TYPES: &[&str] = &[
    "Manga",
    "Manhwa",
    "Manhua",
    "Doujinshi",
    "Eroge",
    "Webtoon",
    "Comic",
];
const LIST: &str = "comic-list";
const SINGLE_ROUTE: bool = false;
const STATUSES: &[(&str, &str)] = &[
    ("All", ""),
    ("Ongoing", "status/on-going"),
    ("Completed", "status/end"),
    ("Hiatus", "status/hiatus"),
    ("Upcoming", "status/upcoming"),
    ("Cancelled", "status/canceled"),
];

#[path = "../../../../../templates/mihon_qwikkomik/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
