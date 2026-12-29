//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/pt/hanmokkuscan and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://hanmokkuscan.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://hanmokkuscan.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "pt";
const NAME: &str = "Hanmokku Scan";
const ID: &str = "org.omnira.pt.hanmokkuscan";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hanmokku Scan · pt manga";
const MATURE: bool = true;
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
const CHAPTER: &str = "Capítulo";
const SITE_ID: &str = "hanmokkuscan";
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
    "Todos os Projetos",
];
const EXCLUDE: &[&str] = &["Anime", "Novel", "Novela", "Capítulo"];
const FILTERS: &[(&str, &[&str])] = &[(
    "Genre",
    &[
        "Ação",
        "Adulto",
        "Aventura",
        "Comédia",
        "Drama",
        "Ecchi",
        "Esporte",
        "Fantasia",
        "Harém",
        "Horror",
        "Isekai",
        "Mistério",
        "Musical",
        "Psicológico",
        "Romance",
        "Sci-Fi",
        "Slice of Life",
        "Sobrenatural",
    ],
)];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
