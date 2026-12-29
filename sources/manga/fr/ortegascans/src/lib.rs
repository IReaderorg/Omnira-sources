//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/ortegascans (Dto.kt, Filters.kt, OrtegaScans.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.ortegascans";
const NAME: &str = "Ortega Scans";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://ortegascans.fr";
const ORIGINS: &[&str] = &["https://ortegascans.fr"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Ortega Scans.";
const MODULE: &str = "ortegascans";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/series?limit=18&page={page}&isOrtegaOnly=false&unreadOnly=false&sort=popular",
        "/api/series?limit=18&page={page}&isOrtegaOnly=false&unreadOnly=false&sort=recent",
        "/api/series?limit=18&page={page}&isOrtegaOnly=false&unreadOnly=false&search={query}",
    ],
    catalog: ["/data", "slug", "title", "coverImage", "/hasMore"],
    details: [
        "/serie/{work}",
        "/manga",
        "title",
        "coverImage",
        "description",
        "author|artist",
        "status",
        "categories",
        "",
    ],
    index: [
        "/serie/{work}",
        "/manga/chapters",
        "number",
        "title",
        "number",
        "createdAt",
        "",
    ],
    reader: ["/serie/{work}/chapter/{chapter}", "/images", "url", "index"],
    filters: &[
        ("tags", "Tags"),
        ("status", "Statut"),
        ("sort", "Trier par"),
        ("minChapters", "Minimum"),
        ("maxChapters", "Maximum"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
