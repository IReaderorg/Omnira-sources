//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/pt/galaxscanlator and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://galaxscanlator.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://galaxscanlator.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "pt";
const NAME: &str = "GALAX Scans";
const ID: &str = "org.omnira.pt.galaxscanlator";
const KIND: &str = "manga";
const DESCRIPTION: &str = "GALAX Scans · pt manga";
const MATURE: bool = true;
const LATEST: bool = true;
const CARDS: &str = "#PopularPosts2 article";
const CARD_TITLE: &str = "h4";
const LINK: &str = "a";
const PROFILE: &str = "#Blog1";
const THUMB: &str = "img[itemprop=image]";
const DESC: &str = "#synopsis";
const TAGS: &str = "";
const AUTHOR: &str = "span#author";
const STATUS: &str = "span[data-status]";
const INFO: &str = "dl";
const LABEL: &str = "dt";
const VALUE: &str = "dd";
const BLOCK: &str = "body";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "galaxscanlator";
const NEW_FEED: bool = true;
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
    (
        "Status",
        &[
            "Ongoing",
            "Completed",
            "Dropped",
            "Upcoming",
            "Hiatus",
            "Cancelled",
        ],
    ),
    (
        "Type",
        &[
            "Manga",
            "Manhua",
            "Manhwa",
            "Novel",
            "Web Novel (JP)",
            "Web Novel (KR)",
            "Web Novel (CN)",
            "Doujinshi",
        ],
    ),
    (
        "Genre",
        &[
            "Action",
            "Adventure",
            "Comedy",
            "Crime",
            "Drama",
            "Ecchi",
            "Fantasy",
            "Harem",
            "Historical",
            "Horror",
            "Isekai",
            "Josei",
            "Magic",
            "Martial Arts",
            "Medical",
            "Military",
            "Music",
            "Mystery",
            "One Shot",
            "Police",
            "Psychological",
            "Reincarnation",
            "Revenge",
            "Romance",
            "School Life",
            "Sci-Fi",
            "Seinen",
            "Shounen",
            "Slice of Life",
            "Sports",
            "Supernatural",
            "Survival",
            "Thriller",
            "Time Travel",
            "Tragedy",
            "Vampire",
        ],
    ),
];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
