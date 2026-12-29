//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/kazescans and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://www.kazescans.com";
const ORIGINS: &[&str] = &[
    "https://www.kazescans.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "tr";
const NAME: &str = "KazeScans";
const ID: &str = "org.omnira.tr.kazescans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "KazeScans · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CARDS: &str = "div.PopularPosts a.pick-card";
const CARD_TITLE: &str = ".pick-title";
const LINK: &str = "";
const PROFILE: &str = ".series-container";
const THUMB: &str = ".series-cover img";
const DESC: &str = ".series-summary p";
const TAGS: &str = ".series-tags .series-tag";
const AUTHOR: &str = "span#author";
const STATUS: &str = "span[data-status]";
const INFO: &str = ".meta-item";
const LABEL: &str = ".meta-label";
const VALUE: &str = ".meta-value";
const BLOCK: &str = "div.reader-content";
const CHAPTER: &str = "Bölüm";
const SITE_ID: &str = "kazescans";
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
const EXCLUDE: &[&str] = &["Anime", "Novel", "Novela", "Bölüm"];
const FILTERS: &[(&str, &[&str])] = &[];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
