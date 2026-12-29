//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/theexiledheavyknightmangaonline and lib-multisrc/solomanga (Apache-2.0).
const SITE: &str = "https://w4.theexiledheavyknight.com";
const ORIGINS: &[&str] = &[
    "https://w4.theexiledheavyknight.com",
    "https://blogger.googleusercontent.com",
    "https://bp.blogspot.com",
    "https://pic.readkakegurui.com",
];
const LANGUAGE: &str = "en";
const NAME: &str = "Read The Exiled Heavy Knight Manga Online";
const ID: &str = "org.omnira.en.theexiledheavyknightmangaonline";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read The Exiled Heavy Knight Manga Online · en manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLE: &str = "The Exiled Heavy Knight";
const LINKS: &str = "ul.scroll-sm a";

#[path = "../../../../../templates/mihon_solomanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
