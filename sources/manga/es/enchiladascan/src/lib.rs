//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/enchiladascan (Dto.kt, EnchiladaScan.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.enchiladascan";
const NAME: &str = "EnchiladaScan";
const LANGUAGE: &str = "es";
const SITE: &str = "https://enchiladascan.github.io/enchiladaweb";
const ORIGINS: &[&str] = &["https://enchiladascan.github.io"];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from EnchiladaScan.";
const MODULE: &str = "enchiladascan";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/catalogo.json", "", "/catalogo.json"],
    cards: ["", "", "", ""],
    next: "",
    prefix: "",
    info: [
        "main.container .manga-title",
        "main.container .manga-cover img@src",
        "main.container .manga-sinopsis",
        "",
        "",
        "",
    ],
    chapters: ["ul#chaptersList > li", "a@href", ".cap-title", ""],
    images: ["", ""],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
