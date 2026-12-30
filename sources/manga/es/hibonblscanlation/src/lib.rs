//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/es/hibonblscanlation and lib-multisrc/zeistmanga (Apache-2.0).
const SITE: &str = "https://hibon-bl.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://hibon-bl.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const LANGUAGE: &str = "es";
const NAME: &str = "Hibon BL Scanlation";
const ID: &str = "org.omnira.es.hibonblscanlation";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hibon BL Scanlation · es manga";
const MATURE: bool = true;
const LATEST: bool = false;
const CARDS: &str = "div.PopularPosts div.grid > figure";
const CARD_TITLE: &str = "figcaption > a";
const LINK: &str = "figcaption > a";
const PROFILE: &str = "body";
const THUMB: &str = "#post-body .tab-content img";
const DESC: &str = "#synopsis";
const TAGS: &str = "#append-info dd a";
const AUTHOR: &str = "";
const STATUS: &str = "";
const INFO: &str = "#extra-info dl, #append-info dl";
const LABEL: &str = "dt";
const VALUE: &str = "dd";
const BLOCK: &str = "div.check-box div.separator";
const CHAPTER: &str = "Capitulo";
const SITE_ID: &str = "hibonblscanlation";
const NEW_FEED: bool = false;
const SERIES: &[&str] = &["Manga"];
const EXCLUDE: &[&str] = &["Anime", "Novel", "Novela", "Capitulo"];
const FILTERS: &[(&str, &[&str])] = &[
    (
        "status",
        &[
            "Activo",
            "Completado",
            "Pausado",
            "Cancelado",
            "Futuro",
            "One-shot",
        ],
    ),
    (
        "genre",
        &[
            "Accion",
            "Aventura",
            "Ciencia ficcion",
            "Comedia",
            "Deportes",
            "Drama",
            "Escolar",
            "Fantasia",
            "Policial",
            "Psicologico",
            "Recuentos de la vida",
            "Romance",
            "Sobrenatural",
            "Terror",
            "Tragedia",
        ],
    ),
];

#[path = "../../../../../templates/mihon_zeistmanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
