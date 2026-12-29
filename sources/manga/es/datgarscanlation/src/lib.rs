//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/es/datgarscanlation and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://datgarscanlation.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://datgarscanlation.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "es";
const NAME: &str = "Dat-Gar Scan";
const ID: &str = "org.omnira.es.datgarscanlation";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Dat-Gar Scan · es manga";
const MATURE: bool = false;
const LATEST: bool = false;
const CARDS: &str = "div.PopularPosts div.grid > figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = ".grid.gtc-235fr";
const THUMB: &str = "img";
const DESC: &str = "#synopsis";
const TAGS: &str = "div.mt-15 > a[rel=tag]";
const AUTHOR: &str = "span#author";
const STATUS: &str = "span[data-status]";
const INFO: &str = ".y6x11p";
const LABEL: &str = "strong";
const VALUE: &str = "span.dt";
const BLOCK: &str = "div.check-box div.separator";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "datgarscanlation";
const NEW_FEED: bool = true;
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
const EXCLUDE: &[&str] = &["Anime", "Novel", "Novela", "Chapter"];
const FILTERS: &[(&str, &[&str])] = &[];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
