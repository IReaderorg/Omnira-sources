//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/lightsaberscanlation and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://lsscanlation.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://lsscanlation.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "id";
const NAME: &str = "Lightsaber Scanlation";
const ID: &str = "org.omnira.id.lightsaberscanlation";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Lightsaber Scanlation · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
const CARDS: &str = "div.PopularPosts div.grid > figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = ".grid.gtc-235fr";
const THUMB: &str = "img";
const DESC: &str = "";
const TAGS: &str = "div.mt-15 > a[rel=tag]";
const AUTHOR: &str = "span#author";
const STATUS: &str = "span[data-status]";
const INFO: &str = ".y6x11p";
const LABEL: &str = "strong";
const VALUE: &str = "span.dt";
const BLOCK: &str = "img[data-original-height]";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "lightsaberscanlation";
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
    ("Type", &["Manga", "Manhua", "Manhwa", "Doujinshi"]),
    (
        "Genre",
        &[
            "Action",
            "Adult",
            "Adventure",
            "BDSM",
            "Comedy",
            "Drama",
            "Fantasy",
            "Full Color",
            "Hentai",
            "historical",
            "Martial Arts",
            "Mature",
            "Mystery",
            "One Shot",
            "Psychological",
            "Romance",
            "School Life",
            "Shounen Ai",
            "Slice of Life",
            "Smut",
            "Supernatural",
            "Vampires",
            "Violence",
            "Webtoon",
            "Yaoi",
        ],
    ),
];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
