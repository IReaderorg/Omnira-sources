//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/inazumanga and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://www.re-yume.my.id";
const ORIGINS: &[&str] = &[
    "https://www.re-yume.my.id",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "id";
const NAME: &str = "ReYume";
const ID: &str = "org.omnira.id.inazumanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ReYume · id manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CARDS: &str = ".pop-card";
const CARD_TITLE: &str = "h4 a";
const LINK: &str = "h4 a";
const PROFILE: &str = "#Blog1";
const THUMB: &str = "img";
const DESC: &str = "#synopsis p";
const TAGS: &str = "#append-info .col-span-2 a[rel=tag]";
const AUTHOR: &str = "";
const STATUS: &str = "span[data-bg]";
const INFO: &str = "#extra-info dl";
const LABEL: &str = "dt";
const VALUE: &str = "dd";
const BLOCK: &str = ".separator";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "inazumanga";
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
    ("Status", &["Ongoing", "Completed", "Dropped"]),
    ("Type", &["Manga", "Manhua"]),
    (
        "Genre",
        &[
            "Action",
            "Adventure",
            "Aliens",
            "Animals",
            "Comedy",
            "Cooking",
            "Crime",
            "Demons",
            "Drama",
            "Ecchi",
            "Fantasy",
            "Game",
            "Gender Bender",
            "Ghosts",
            "Gore",
            "Harem",
            "Historical",
            "Horror",
            "Isekai",
            "Josei",
            "Magic",
            "Martial Arts",
            "Mature",
            "Military",
            "Monsters",
            "Music",
            "Mystery",
            "Psychological",
            "Reincarnation",
            "Romance",
            "School Life",
            "Sci-Fi",
            "Seinen",
            "Shoujo",
            "Shounen",
            "Slice of Life",
            "Sports",
            "Supernatural",
            "Survival",
            "Thriller",
            "Tragedy",
            "Vampire",
            "Yuri",
        ],
    ),
];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
