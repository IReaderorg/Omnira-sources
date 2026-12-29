//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/zonatmoto (Dto.kt, Filters.kt, ZonatmoTo.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.zonatmoto";
const NAME: &str = "Zonatmo.to (unoriginal)";
const LANGUAGE: &str = "es";
const SITE: &str = "https://zonatmo.to";
const ORIGINS: &[&str] = &["https://zonatmo.to", "https://cdn.zonatmo.to"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Zonatmo.to (unoriginal).";
const MODULE: &str = "zonatmoto";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/wp-api/api/tops/views/month?postType=any&postsPerPage=50",
        "/wp-api/api/listing/manga?page={page}&orderBy=post_modified",
        "/wp-api/api/listing/manga?page={page}&search={query}",
    ],
    catalog: [
        "/data/items",
        "slug",
        "title",
        "cover",
        "/data/pagination/has_next",
    ],
    details: [
        "/wp-api/api/single/manga/{work}",
        "/data",
        "title",
        "cover",
        "overview",
        "author",
        "",
        "",
        "",
    ],
    index: [
        "/wp-api/api/single/manga/{work}/chapters?page={page}&postsPerPage=50&order=asc",
        "/data/items",
        "slug",
        "title",
        "chapter_number",
        "release_date",
        "/data/pagination/has_next",
    ],
    reader: [
        "/wp-api/api/single/manga/{work}/{chapter}",
        "/data/chapter/images",
        "image_url",
        "page_number",
    ],
    filters: &[
        ("genres[]", "Géneros"),
        ("status[]", "Estado"),
        ("type[]", "Tipo"),
    ],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
