//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/spicyscan (Dto.kt, Filters.kt, SpicyScan.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.spicyscan";
const NAME: &str = "Spicy Scan";
const LANGUAGE: &str = "es";
const SITE: &str = "https://spicyseries.com";
const ORIGINS: &[&str] = &["https://spicyseries.com", "https://back.spicyseries.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Spicy Scan.";
const MODULE: &str = "spicyscan";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://back.spicyseries.com/filtrar?page={page}&limit=12&sort=desc&gendersId=&origin=&state=&loading=true&orderBy=6",
        "https://back.spicyseries.com/filtrar?page={page}&limit=12&sort=desc&gendersId=&origin=&state=&loading=true&orderBy=3",
        "https://back.spicyseries.com/home/buscar?query={query}",
    ],
    catalog: ["/data", "slug", "name", "urlImg", "/meta/last_page"],
    details: [
        "https://back.spicyseries.com/serie/{work}",
        "/serie",
        "name",
        "urlImg",
        "sinopsis",
        "",
        "stateId",
        "genders",
        "name",
    ],
    index: [
        "https://back.spicyseries.com/serie/{work}",
        "/serie/chapters",
        "slug",
        "",
        "num",
        "createdAt",
        "",
    ],
    reader: [
        "https://back.spicyseries.com/serie/{work}/{chapter}/",
        "/pageches",
        "urlImg",
        "",
    ],
    filters: &[
        ("orderBy", "Orden"),
        ("sort", "Dirección"),
        ("gendersId", "Géneros"),
        ("origin", "Origen"),
        ("state", "Estado"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
