//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/es/jentranslation and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://jentranslation11.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://jentranslation11.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "es";
const NAME: &str = "JenTranslation";
const ID: &str = "org.omnira.es.jentranslation";
const KIND: &str = "manga";
const DESCRIPTION: &str = "JenTranslation · es manga";
const MATURE: bool = true;
const LATEST: bool = false;
const CARDS: &str = "div.PopularPosts div.grid > figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = "body";
const THUMB: &str = "[data-separator] .separator img";
const DESC: &str = "#syn_bod";
const TAGS: &str = "#post-title + div span[type], #post-title + div a[rel=tag]";
const AUTHOR: &str = "";
const STATUS: &str = "#post-title + div span.capitalize";
const INFO: &str = "#extra-info dl, #append-info dl";
const LABEL: &str = "dt";
const VALUE: &str = "dd";
const BLOCK: &str = "div.check-box div.separator";
const CHAPTER: &str = "Chapter";
const SITE_ID: &str = "jentranslation";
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
    ("status", &["Ongoing", "Completed"]),
    (
        "genre",
        &[
            "Ciencia Ficción",
            "Comedia",
            "Drama",
            "Erótico",
            "Fantasía",
            "Omegaverse",
            "Poliamor",
            "Psicológico",
            "Recuentos de la vida",
            "Reencarnación",
            "Romance",
            "Shounen Ai",
            "Smut",
            "Sobrenatural",
            "Tragedia",
            "Trauma",
            "Triángulo amoroso",
            "Vida Escolar",
        ],
    ),
];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
