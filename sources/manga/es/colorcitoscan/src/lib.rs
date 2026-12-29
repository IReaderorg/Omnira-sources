//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/colorcitoscan (ColorcitoScan.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.colorcitoscan";
const NAME: &str = "Colorcito Scan";
const LANGUAGE: &str = "es";
const SITE: &str = "https://coloresito.site";
const ORIGINS: &[&str] = &["https://coloresito.site"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Colorcito Scan.";
const MODULE: &str = "colorcitoscan";

const CONFIG: provider::Api = provider::Api {
    routes: ["/api/comics", "/api/comics", "/api/comics"],
    catalog: ["/response", "slug", "name", "urlImg", ""],
    details: [
        "/api/showProject/{work}",
        "/response",
        "name",
        "urlImg",
        "sinopsis",
        "artists",
        "state/estado",
        "genders",
        "",
    ],
    index: [
        "/api/showProject/{work}",
        "/response/lastChapters",
        "slug",
        "name",
        "num",
        "created_at",
        "",
    ],
    reader: ["/ver/{work}/{chapter}", "", ".", ""],
    filters: &[
        ("_genres", "Géneros"),
        ("_state", "Estado"),
        ("_sort", "Orden (popular, latest, title)"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
