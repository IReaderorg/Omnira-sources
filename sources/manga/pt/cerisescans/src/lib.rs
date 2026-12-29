//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/cerisescans (CeriseScan.kt, Dto.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.cerisescans";
const NAME: &str = "Cerise Scan";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://loverstoon.net";
const ORIGINS: &[&str] = &["https://loverstoon.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Cerise Scan.";
const MODULE: &str = "cerisescans";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/comics?page={page}&limit=50&sort=views",
        "/api/comics?page={page}&limit=50&sort=recent",
        "/api/comics?page={page}&limit=50&search={query}",
    ],
    catalog: ["/data", "slug", "title", "coverImage", "/totalPages"],
    details: [
        "/api/comics/{work}",
        "",
        "title",
        "coverImage",
        "description",
        "author|artist",
        "status",
        "genres",
        "",
    ],
    index: [
        "/api/comics/{work}",
        "/lastChapters",
        "id",
        "title",
        "number",
        "createdAt",
        "",
    ],
    reader: ["/api/chapter-images?chapterId={chapter}", "", ".", ""],
    filters: &[("genre", "Gênero"), ("status", "Status")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
