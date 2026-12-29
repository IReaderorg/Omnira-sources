//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/dynasty (Dto.kt, Dynasty.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.dynasty";
const NAME: &str = "Dynasty";
const LANGUAGE: &str = "es";
const SITE: &str = "https://manhuako.net";
const ORIGINS: &[&str] = &["https://manhuako.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Dynasty.";
const MODULE: &str = "dynasty";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/mangas?page={page}&limit=20&sort=popular",
        "/api/mangas?page={page}&limit=20&sort=newest",
        "/api/mangas?page={page}&limit=20&search={query}",
    ],
    catalog: ["/data", "id", "title", "cover_image", "/totalPages"],
    details: [
        "/api/mangas/{work}",
        "/data",
        "title",
        "cover_image",
        "description",
        "author|artist",
        "status",
        "",
        "",
    ],
    index: [
        "/api/chapters/paginated?manga_id={work}&page={page}&limit=100&sort=desc",
        "/chapters",
        "id",
        "title",
        "number",
        "created_at",
        "/totalPages",
    ],
    reader: [
        "/api/chapter-pages?chapter_id={chapter}",
        "",
        "image_url",
        "",
    ],
    filters: &[
        ("genre", "Género"),
        ("sort", "Orden (popular, newest, rating, az)"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
