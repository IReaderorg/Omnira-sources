//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/insanosscan (Dto.kt, InsanosScan.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.insanosscan";
const NAME: &str = "InsanosScan";
const LANGUAGE: &str = "es";
const SITE: &str = "https://insanoslibrary.com";
const ORIGINS: &[&str] = &["https://insanoslibrary.com"];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from InsanosScan.";
const MODULE: &str = "insanosscan";

const CONFIG: provider::Api = provider::Api {
    routes: ["/series", "", "/series"],
    catalog: ["", "id", "title", "cover_image", ""],
    details: [
        "/series/{work}",
        "",
        "title",
        "cover_image",
        "description",
        "",
        "status",
        "genre",
        "",
    ],
    index: [
        "/series/{work}/chapters",
        "",
        "id",
        "",
        "chapter_number",
        "created_at",
        "",
    ],
    reader: ["/series/{work}/chapters/{chapter}/pages", "/pages", ".", ""],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
