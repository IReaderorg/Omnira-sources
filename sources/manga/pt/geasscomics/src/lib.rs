//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/geasscomics (GeassComics.kt, GeassComicsDto.kt, GeassComicsFilters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.geasscomics";
const NAME: &str = "Geass Comics";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://geasscomics.xyz";
const ORIGINS: &[&str] = &["https://geasscomics.xyz", "https://api.geasscomics.xyz"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Geass Comics.";
const MODULE: &str = "geasscomics";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.geasscomics.xyz/api/works?page={page}&limit=24&safe=true&sortBy=rating",
        "https://api.geasscomics.xyz/api/works?page={page}&limit=24&safe=true&sortBy=recent",
        "https://api.geasscomics.xyz/api/works?page={page}&limit=24&safe=true&q={query}",
    ],
    catalog: [
        "/data/items",
        "slug",
        "title",
        "coverLarge|cover",
        "/data/pageCount",
    ],
    details: [
        "https://api.geasscomics.xyz/api/works/{work}",
        "/data",
        "title",
        "coverLarge|cover",
        "synopsis",
        "",
        "status",
        "tags",
        "",
    ],
    index: [
        "https://api.geasscomics.xyz/api/works/{work}",
        "/data/chapters",
        "number",
        "title",
        "number",
        "releasedAt",
        "",
    ],
    reader: [
        "https://api.geasscomics.xyz/api/works/{work}/chapters/{chapter}",
        "/data/pages",
        ".",
        "",
    ],
    filters: &[
        ("sortBy", "Ordem"),
        ("sortDir", "Direção"),
        ("types", "Tipos"),
        ("status", "Status"),
        ("genres", "Gêneros"),
        ("tags", "Tags"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
