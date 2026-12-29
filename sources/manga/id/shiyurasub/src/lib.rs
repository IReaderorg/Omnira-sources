//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/shiyurasub and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://shiyurasub.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://shiyurasub.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "id";
const NAME: &str = "ShiyuraSub";
const ID: &str = "org.omnira.id.shiyurasub";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ShiyuraSub · id manga";
const MATURE: bool = false;
const LATEST: bool = false;
const CARDS: &str = "div.PopularPosts div.grid > figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = ".grid.gtc-235fr";
const THUMB: &str = "img";
const DESC: &str = "#synopsis ~ p";
const TAGS: &str = "div.mt-15 > a[rel=tag]";
const AUTHOR: &str = "span#author";
const STATUS: &str = "span[data-status]";
const INFO: &str = ".y6x11p";
const LABEL: &str = "strong";
const VALUE: &str = "span.dt";
const BLOCK: &str = "div.check-box div.separator";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "shiyurasub";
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
