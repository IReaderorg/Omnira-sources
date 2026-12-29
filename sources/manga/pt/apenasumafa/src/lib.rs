//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/pt/apenasumafa and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://apenasuma-fa.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://apenasuma-fa.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "pt";
const NAME: &str = "Apenas Uma Fã";
const ID: &str = "org.omnira.pt.apenasumafa";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Apenas Uma Fã · pt manga";
const MATURE: bool = false;
const LATEST: bool = false;
const CARDS: &str = "div.PopularPosts div.grid > figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = "#main";
const THUMB: &str = ".hidden img";
const DESC: &str = "#syn_bod";
const TAGS: &str = "a[href*='search/label'].leading-none";
const AUTHOR: &str = "span#tauther";
const STATUS: &str = "div[class*=bg-green] span";
const INFO: &str = ".y6x11p";
const LABEL: &str = "strong";
const VALUE: &str = "span.dt";
const BLOCK: &str = "#reader div.separator";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "apenasumafa";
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
const EXCLUDE: &[&str] = &["Anime", "Novel", "Novela", "Chapter"];
const FILTERS: &[(&str, &[&str])] = &[];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
