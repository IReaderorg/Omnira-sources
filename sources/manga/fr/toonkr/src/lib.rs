//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/toonkr (Dto.kt, Filters.kt, Toonkr.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.toonkr";
const NAME: &str = "Toonkr";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://toonkr.org";
const ORIGINS: &[&str] = &["https://toonkr.org"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Toonkr.";
const MODULE: &str = "toonkr";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/public/browse?page={page}&sort=popular",
        "/api/public/browse?page={page}&sort=recent",
        "/api/public/search?q={query}",
    ],
    catalog: ["/items", "slug", "title", "cover", "total/24"],
    details: [
        "/api/public/series/{work}",
        "",
        "title",
        "cover",
        "synopsis",
        "",
        "status",
        "genres",
        "",
    ],
    index: [
        "/api/public/series/{work}/chapters",
        "",
        "id",
        "title",
        "number",
        "",
        "",
    ],
    reader: ["/api/public/chapters/{chapter}/pages", "", "url", ""],
    filters: &[("sort", "Tri"), ("category", "Catégorie")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
