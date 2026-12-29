//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/lectortmoonlineunoriginal (Dto.kt, Filters.kt, LectorTmoOnlineUnoriginal.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.lectortmoonlineunoriginal";
const NAME: &str = "LectorTmo.online (unoriginal)";
const LANGUAGE: &str = "es";
const SITE: &str = "https://lectortmo.online";
const ORIGINS: &[&str] = &["https://lectortmo.online"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from LectorTmo.online (unoriginal).";
const MODULE: &str = "lectortmoonlineunoriginal";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/mangas?lang=es&per_page=30&page={page}&order=views",
        "/api/mangas?lang=es&per_page=30&page={page}&order=date",
        "/api/mangas?lang=es&per_page=30&page={page}&q={query}",
    ],
    catalog: ["/data", "slug", "title", "cover", "/meta/last_page"],
    details: [
        "/api/mangas/{work}",
        "/data",
        "title",
        "cover",
        "synopsis",
        "author|artist",
        "status",
        "genres",
        "name",
    ],
    index: [
        "/api/mangas/{work}",
        "/data/chapters",
        "slug",
        "title",
        "number",
        "published_at",
        "",
    ],
    reader: ["/api/chapters/{chapter}", "/data/pages", ".", ""],
    filters: &[
        ("order", "Orden"),
        ("genre", "Género"),
        ("type", "Tipo"),
        ("status", "Estado"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
