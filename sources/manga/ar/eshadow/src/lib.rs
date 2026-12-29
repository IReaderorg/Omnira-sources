//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/eshadow (Dto.kt, Eshadow.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.eshadow";
const NAME: &str = "EShadow";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://shadowss.net";
const ORIGINS: &[&str] = &["https://shadowss.net"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from EShadow.";
const MODULE: &str = "eshadow";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/manga?q=&status=",
        "/api/manga?q=&status=",
        "/api/manga?q={query}",
    ],
    catalog: ["/items", "slug", "title", "cover", ""],
    details: [
        "/api/manga/{work}",
        "/manga",
        "title",
        "cover",
        "description",
        "author|artist",
        "status",
        "genres",
        "",
    ],
    index: [
        "/api/manga/{work}",
        "/manga/chapters",
        "id",
        "title",
        "number",
        "publishedAt",
        "",
    ],
    reader: ["/api/chapters/{chapter}", "/chapter/pages", ".", ""],
    filters: &[
        ("status", "الحالة"),
        ("_sort", "الترتيب (popular, rating, title, updated)"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
