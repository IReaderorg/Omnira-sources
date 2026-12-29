//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/rimuscans (Dto.kt, Filters.kt, RimuScans.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.rimuscans";
const NAME: &str = "Rimu Scans";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://rimucomics.com";
const ORIGINS: &[&str] = &["https://rimucomics.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Rimu Scans.";
const MODULE: &str = "rimuscans";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/series?sort=popular&page={page}",
        "/",
        "/api/series?search={query}&page={page}",
    ],
    catalog: ["/series", "slug", "title", "cover_url|cover", "/has_more"],
    details: [
        "/manga/{work}",
        "",
        "name",
        "image",
        "description",
        "author/name|illustrator/name",
        "",
        "genre",
        "",
    ],
    index: [
        "/manga/{work}",
        "/chapters",
        "number",
        "title",
        "number",
        "releaseDate",
        "",
    ],
    reader: ["/read/{work}/{chapter}", "/images", "url", "order"],
    filters: &[
        ("sort", "Trier"),
        ("types", "Types"),
        ("status", "Statut"),
        ("min_chapters", "Minimum"),
        ("genres", "Genres"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
