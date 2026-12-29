//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ar/mangaailand and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://manga-ai-land.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://manga-ai-land.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "ar";
const NAME: &str = "Manga Ai Land";
const ID: &str = "org.omnira.ar.mangaailand";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Ai Land · ar manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CARDS: &str = "div.PopularPosts div.grid > figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = ".grid.gtc-235fr";
const THUMB: &str = "img";
const DESC: &str = "#synopsis";
const TAGS: &str = "div.mt-15 > a[rel=tag]";
const AUTHOR: &str = "span#author";
const STATUS: &str = "span[data-status]";
const INFO: &str = ".y6x11p";
const LABEL: &str = "strong";
const VALUE: &str = "span.dt";
const BLOCK: &str = "div.check-box div.separator";
const CHAPTER: &str = "فصل";
const SITE_ID: &str = "mangaailand";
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
const EXCLUDE: &[&str] = &["Anime", "Novel", "Novela", "فصل"];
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
            "تراجيدي",
            "تاريخي",
            "أكشن",
            "خيالي",
            "جيشي",
            "تشويق",
            "سينين",
            "سحري",
            "دراما",
            "عصابات",
            "عسكري",
            "شونين",
            "مغامرة",
            "فنون قتالية",
            "غموض",
            "وحوش",
            "نجاة",
            "نفسي",
        ],
    ),
];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
