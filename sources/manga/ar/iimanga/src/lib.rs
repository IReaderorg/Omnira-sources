//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/iimanga (ARESManga.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.iimanga";
const NAME: &str = "ARESManga";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://fl-ares.com";
const ORIGINS: &[&str] = &["https://fl-ares.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from ARESManga.";
const MODULE: &str = "iimanga";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/catalog?chapters_from=1&page={page}&sort=votes",
        "/api/home/updates?offset={offset30}",
        "/api/catalog?chapters_from=1&page={page}&q={query}",
    ],
    catalog: ["/items", "slug", "title", "poster", "/hasMore"],
    details: [
        "/manga/{work}",
        "",
        "title",
        "",
        "description",
        "author|artist",
        "status",
        "genreLabels",
        "",
    ],
    index: [
        "/manga/{work}",
        "/chapters",
        "number",
        "title",
        "number",
        "createdAt",
        "",
    ],
    reader: [
        "/api/manga/{work}/chapter/{chapter}",
        "/chapter/pages",
        ".",
        "",
    ],
    filters: &[
        ("sort", "ترتيب"),
        ("order", "اتجاه"),
        ("year", "السنة"),
        ("genreStrict", "مطابقة الأنواع"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
