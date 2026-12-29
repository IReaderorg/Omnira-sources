//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/murimscan and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://www.murimscans.site";
const ORIGINS: &[&str] = &[
    "https://www.murimscans.site",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "en";
const NAME: &str = "MurimScan";
const ID: &str = "org.omnira.en.murimscan";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MurimScan · en manga";
const MATURE: bool = true;
const LATEST: bool = false;
const CARDS: &str = "div.PopularPosts div.grid > figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = "main";
const THUMB: &str = "img";
const DESC: &str = ".entry-content";
const TAGS: &str = "h1.entry-title + div > span:first-child, h1.entry-title ~ div a[rel=tag]";
const AUTHOR: &str = "span#author";
const STATUS: &str = "h1.entry-title + div > span:nth-child(3)";
const INFO: &str = ".y6x11p";
const LABEL: &str = "strong";
const VALUE: &str = "span.dt";
const BLOCK: &str = ".chapter-raw-content:not(.chapter-raw-content ~ .chapter-raw-content)";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "murimscan";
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
