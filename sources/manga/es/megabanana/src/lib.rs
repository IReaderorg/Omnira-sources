//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/megabanana (CategoryFilter.kt, Dto.kt, MegaBanana.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.megabanana";
const NAME: &str = "MegaBanana";
const LANGUAGE: &str = "es";
const SITE: &str = "https://megabanana.mx";
const ORIGINS: &[&str] = &["https://megabanana.mx"];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from MegaBanana.";
const MODULE: &str = "megabanana";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/wp-json/megabanana/v1/catalog?per_page=48&page={page}",
        "",
        "/wp-json/megabanana/v1/catalog?per_page=48&page={page}&search={query}",
    ],
    catalog: ["/items", "id", "title", "thumbnail", "/pages"],
    details: [
        "/wp-json/wp/v2/posts/{work}?_embed=wp:featuredmedia,wp:term&_fields=id,title,content,_links,_embedded",
        "",
        "title/rendered",
        "_embedded/wp:featuredmedia/0/source_url",
        "content/rendered",
        "",
        "",
        "",
        "",
    ],
    index: [
        "/wp-json/megabanana/v1/reader/{work}",
        "/chapters",
        "number",
        "title",
        "number",
        "",
        "",
    ],
    reader: [
        "/wp-json/megabanana/v1/reader/{work}?chapter={chapter}",
        "/pages",
        ".",
        "",
    ],
    filters: &[("category", "Categoría")],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
