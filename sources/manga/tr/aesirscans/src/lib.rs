//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/aesirscans and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://www.aesirscans.site";
const ORIGINS: &[&str] = &[
    "https://www.aesirscans.site",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "tr";
const NAME: &str = "AesirScans";
const ID: &str = "org.omnira.tr.aesirscans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "AesirScans · tr manga";
const MATURE: bool = false;
const LATEST: bool = false;
const CARDS: &str = "div.PopularPosts div.grid > figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = "article.hentry";
const THUMB: &str = ".entry-content .separator img";
const DESC: &str = ".synopsis";
const TAGS: &str = "h1.entry-title + div > span:first-child, a[rel=tag]";
const AUTHOR: &str = "span#author";
const STATUS: &str = "h1.entry-title + div > span:last-child";
const INFO: &str = ".infotable .fmed";
const LABEL: &str = "b";
const VALUE: &str = "span";
const BLOCK: &str = "div.check-box div.separator";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "aesirscans";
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

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
pub mod zeist;

omnira_source_sdk::export_extended_source!(reader::Reader);
