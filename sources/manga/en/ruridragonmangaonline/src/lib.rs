//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/ruridragonmangaonline and lib-multisrc/solomanga (Apache-2.0).
const SITE: &str = "https://w2.ruridragon.com";
const ORIGINS: &[&str] = &[
    "https://w2.ruridragon.com",
    "https://blogger.googleusercontent.com",
    "https://bp.blogspot.com",
];
const LANGUAGE: &str = "en";
const NAME: &str = "RuriDragon Manga Online";
const ID: &str = "org.omnira.en.ruridragonmangaonline";
const KIND: &str = "manga";
const DESCRIPTION: &str = "RuriDragon Manga Online · en manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLE: &str = "RuriDragon";
const LINKS: &str = "#ceo_latest_comics_widget-3 a";

#[path = "../../../../../templates/mihon_solomanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
