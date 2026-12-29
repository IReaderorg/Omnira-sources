//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/iniotaku and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://www.iniotaku2.com";
const ORIGINS: &[&str] = &[
    "https://www.iniotaku2.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "id";
const NAME: &str = "IniOtaku";
const ID: &str = "org.omnira.id.iniotaku";
const KIND: &str = "manga";
const DESCRIPTION: &str = "IniOtaku · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
const CARDS: &str = "div.PopularPosts div.grid > article";
const CARD_TITLE: &str = "h3 > a";
const LINK: &str = "h3 > a";
const PROFILE: &str = "main";
const THUMB: &str = "img";
const DESC: &str = "#synopsis";
const TAGS: &str = "aside dl a[rel=tag]";
const AUTHOR: &str = "span#author";
const STATUS: &str = "span[data-status]";
const INFO: &str = "#extra-info dl";
const LABEL: &str = "dt";
const VALUE: &str = "dd";
const BLOCK: &str = "#reader";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "iniotaku";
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
const FILTERS: &[(&str, &[&str])] = &[
    ("Status", &["Ongoing", "Completed"]),
    ("Type", &["Manga", "Manhwa"]),
    (
        "Genre",
        &[
            "Action",
            "Adaptation",
            "Adventure",
            "Bloody",
            "Comedy",
            "Crime",
            "Demons",
            "Drama",
            "Ecchi",
            "Fantasy",
            "Harem",
            "Historical",
            "Isekai",
            "Josei",
            "Magic",
            "Mature",
            "Monster Girl",
            "Monsters",
            "Music",
            "Mystery",
            "NSFW",
            "One-Shot",
            "Psychological",
            "Romance",
            "Royal family",
            "School Life",
            "Sci-Fi",
            "Seinen",
            "Shounen",
            "Slice of Life",
            "Smut",
            "Supernatural",
            "Tragedy",
            "Web Comic",
        ],
    ),
];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
