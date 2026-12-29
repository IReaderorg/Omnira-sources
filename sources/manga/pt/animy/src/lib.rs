//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/animy (Animy.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.animy";
const NAME: &str = "Animy";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://animy.net";
const ORIGINS: &[&str] = &["https://animy.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Animy.";
const MODULE: &str = "animy";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/v1/mangas?offset={offset24}&limit=24&sort=popular",
        "/api/v1/mangas?offset={offset24}&limit=24&sort=released&released=1",
        "/api/v1/mangas?offset={offset24}&limit=24&search={query}",
    ],
    catalog: ["/items", "id", "t", "cover", "total/24"],
    details: [
        "/api/v1/mangas/{work}",
        "",
        "t",
        "cover",
        "desc",
        "au",
        "status",
        "g",
        "",
    ],
    index: [
        "/api/v1/mangas/{work}",
        "/chapters",
        "number",
        "",
        "number",
        "date",
        "",
    ],
    reader: [
        "/api/v1/mangas/{work}/chapters/{chapter}",
        "/pages",
        "imageUrl",
        "number",
    ],
    filters: &[("genre", "Gênero"), ("status", "Status")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
