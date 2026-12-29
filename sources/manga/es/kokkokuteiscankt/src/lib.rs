//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/es/kokkokuteiscankt and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://kokkokuteisukyankt.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://kokkokuteisukyankt.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "es";
const NAME: &str = "Kokkokutei Scan KT";
const ID: &str = "org.omnira.es.kokkokuteiscankt";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Kokkokutei Scan KT · es manga";
const MATURE: bool = true;
const LATEST: bool = false;
const CARDS: &str = "div.PopularPosts div.grid > figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = "#main";
const THUMB: &str = "img";
const DESC: &str = "#synopsis";
const TAGS: &str = "a[rel=tag]";
const AUTHOR: &str = "span#author";
const STATUS: &str = "span[data-status]";
const INFO: &str = "#extra-info > dl";
const LABEL: &str = "dt";
const VALUE: &str = "dd";
const BLOCK: &str = "article#reader div.separator";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "kokkokuteiscankt";
const NEW_FEED: bool = false;
const SERIES: &[&str] = &[
    "Series",
    "Manga",
    "Manhwa",
    "Manhua",
    "Doujinshi",
    "Web Novel (JP)",
    "Web Novel (KR)",
    "Web Novel (CN)",
];
const EXCLUDE: &[&str] = &["Anime", "Novel", "Novela", "Chapter", "LN"];
const FILTERS: &[(&str, &[&str])] = &[];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
