//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/lectormangalat (Dto.kt, LectorMangaLat.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.lectormangalat";
const NAME: &str = "LectorManga.lat";
const LANGUAGE: &str = "es";
const SITE: &str = "https://lector-mangas.lat";
const ORIGINS: &[&str] = &["https://lector-mangas.lat", "https://api.zerocomics.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from LectorManga.lat.";
const MODULE: &str = "lectormangalat";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.zerocomics.net/api/series?sort=views&page={page}",
        "https://api.zerocomics.net/api/series?page={page}",
        "https://api.zerocomics.net/api/series?q={query}&page={page}",
    ],
    catalog: ["/data", "slug", "titulo", "portada", "/meta/last_page"],
    details: [
        "https://api.zerocomics.net/api/series/{work}",
        "/data",
        "titulo",
        "portada",
        "sinopsis",
        "",
        "estado",
        "generos",
        "",
    ],
    index: [
        "https://api.zerocomics.net/api/series/{work}",
        "/data/capitulos",
        "id",
        "titulo",
        "numero",
        "publicado_en",
        "",
    ],
    reader: [
        "https://api.zerocomics.net/api/capitulos/{chapter}",
        "/data/paginas",
        ".",
        "",
    ],
    filters: &[("sort", "Orden"), ("estado", "Estado")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
