//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/risentoons (Dto.kt, Filters.kt, Risentoons.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.risentoons";
const NAME: &str = "Risentoons";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://risentoons.xyz";
const ORIGINS: &[&str] = &["https://risentoons.xyz"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Risentoons.";
const MODULE: &str = "risentoons";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/mangas?limit=24&page={page}&sort=views",
        "/api/mangas?limit=24&page={page}",
        "/api/mangas?limit=24&page={page}&search={query}",
    ],
    catalog: ["/data", "slug", "title", "cover_image", "total/24"],
    details: [
        "/api/mangas/{work}",
        "/data",
        "title",
        "cover_image",
        "synopsis",
        "author|artist",
        "status",
        "genres",
        "",
    ],
    index: [
        "/api/mangas/{work}/chapters?order=desc",
        "/chapters",
        "id",
        "title",
        "number",
        "created_at",
        "",
    ],
    reader: [
        "/api/mangas/chapters/{chapter}/pages",
        "/pages",
        "image_url",
        "page_number",
    ],
    filters: &[
        ("sort", "Ordem"),
        ("type_filter", "Tipo"),
        ("status", "Status"),
        ("genres", "Gêneros"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
