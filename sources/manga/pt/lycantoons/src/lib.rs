//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/lycantoons (Dto.kt, Filters.kt, LycanToons.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.lycantoons";
const NAME: &str = "Lycan Toons";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://lycantoons.com";
const ORIGINS: &[&str] = &["https://lycantoons.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Lycan Toons.";
const MODULE: &str = "lycantoons";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/metrics/popular?limit=20&page={page}",
        "/api/metrics/recently-updated?limit=20&page={page}",
        "/api/series",
    ],
    catalog: ["/data", "slug", "title", "coverUrl", "/pagination/hasNext"],
    details: [
        "/series/{work}",
        "",
        "title",
        "coverUrl",
        "description",
        "author|artist",
        "status",
        "genre",
        "",
    ],
    index: [
        "/series/{work}/1",
        "/capitulos",
        "numero",
        "",
        "numero",
        "createdAt",
        "",
    ],
    reader: ["/api/chapters/{chapter}/view-pages", "/pages", ".", ""],
    filters: &[("_type", "Tipo"), ("_status", "Status"), ("_tags", "Tags")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
