//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ar/comicverse and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://arcomixverse.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://arcomixverse.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "ar";
const NAME: &str = "Comic Verse";
const ID: &str = "org.omnira.ar.comicverse";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comic Verse · ar manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CARDS: &str = "div.PopularPosts figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = ".grid.gtc-235fr";
const THUMB: &str = "img";
const DESC: &str = "#synopsis";
const TAGS: &str = ".cv-genres-above-story > a[rel=tag]";
const AUTHOR: &str = "span#author";
const STATUS: &str = "span[data-status]";
const INFO: &str = ".y6x11p";
const LABEL: &str = "strong";
const VALUE: &str = "span.dt";
const BLOCK: &str = "#cvOriginal";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "comicverse";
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
