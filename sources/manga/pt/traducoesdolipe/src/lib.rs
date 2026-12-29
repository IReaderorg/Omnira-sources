//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/pt/traducoesdolipe and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://traducoesdolipe.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://traducoesdolipe.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "pt";
const NAME: &str = "Traduções do Lipe";
const ID: &str = "org.omnira.pt.traducoesdolipe";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Traduções do Lipe · pt manga";
const MATURE: bool = false;
const LATEST: bool = false;
const CARDS: &str = "div.PopularPosts div.grid > figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = ".main-content";
const THUMB: &str = "img";
const DESC: &str = ".synopsis";
const TAGS: &str = ".genres a";
const AUTHOR: &str = "";
const STATUS: &str = ".status";
const INFO: &str = "li";
const LABEL: &str = "";
const VALUE: &str = "span";
const BLOCK: &str = "div.check-box div.separator";
const CHAPTER: &str = "Capítulo";
const SITE_ID: &str = "traducoesdolipe";
const NEW_FEED: bool = false;
const SERIES: &[&str] = &["Projeto"];
const EXCLUDE: &[&str] = &["Anime", "Novel", "Novela", "Capítulo"];
const FILTERS: &[(&str, &[&str])] = &[(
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
)];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
