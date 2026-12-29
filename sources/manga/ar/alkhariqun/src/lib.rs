//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/alkhariqun (Alkhariqun.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.alkhariqun";
const NAME: &str = "Alkhariqun";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://skrolls.alkhariqun.com";
const ORIGINS: &[&str] = &["https://skrolls.alkhariqun.com"];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Alkhariqun.";
const MODULE: &str = "alkhariqun";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/comics?page={page}",
        "",
        "/comics?title={query}&page={page}",
    ],
    catalog: [
        "/comics/data",
        "slug",
        "title",
        "featured_image/path",
        "/comics/meta/last_page",
    ],
    details: [
        "/comics/{work}",
        "/comic",
        "title",
        "featured_image/path",
        "description",
        "author",
        "",
        "categories",
        "name",
    ],
    index: [
        "/comics/{work}",
        "/comic/chapters",
        "slug",
        "title",
        "number",
        "publish_at",
        "",
    ],
    reader: [
        "/comics/{work}/chapters/{chapter}",
        "/chapterImages",
        ".",
        "",
    ],
    filters: &[("author", "المؤلف"), ("categories[]", "التصنيف")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
