//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/pt/temakimangas and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://temakimangas.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://temakimangas.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "pt";
const NAME: &str = "Temaki mangás";
const ID: &str = "org.omnira.pt.temakimangas";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Temaki mangás · pt manga";
const MATURE: bool = true;
const LATEST: bool = true;
const CARDS: &str = "#PopularPosts2 article";
const CARD_TITLE: &str = "h3";
const LINK: &str = "h3 a";
const PROFILE: &str = "header";
const THUMB: &str = ".thumb";
const DESC: &str = "#synopsis";
const TAGS: &str = "";
const AUTHOR: &str = "span#author";
const STATUS: &str = "[data-status]";
const INFO: &str = "dl";
const LABEL: &str = "dt";
const VALUE: &str = "dd";
const BLOCK: &str = "#reader div.separator";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "temakimangas";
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
