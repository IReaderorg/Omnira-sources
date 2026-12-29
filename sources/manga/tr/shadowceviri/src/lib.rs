//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/shadowceviri and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://shadowceviri.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://shadowceviri.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "tr";
const NAME: &str = "Shadow Çeviri";
const ID: &str = "org.omnira.tr.shadowceviri";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Shadow Çeviri · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CARDS: &str = ".PopularPosts article";
const CARD_TITLE: &str = ".post-title a";
const LINK: &str = ".item-thumbnail > a";
const PROFILE: &str = "#main";
const THUMB: &str = "img";
const DESC: &str = "#synopsis";
const TAGS: &str = "div.mt-15 > a[rel=tag]";
const AUTHOR: &str = "span#author";
const STATUS: &str = "span[data-status]";
const INFO: &str = ".y6x11p";
const LABEL: &str = "strong";
const VALUE: &str = "span.dt";
const BLOCK: &str = "div.separator";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "shadowceviri";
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
