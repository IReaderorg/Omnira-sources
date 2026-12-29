//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/toonbr (ToonBr.kt, ToonBrDto.kt, ToonBrFilters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.toonbr";
const NAME: &str = "ToonBr";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://beta.toonbr.com";
const ORIGINS: &[&str] = &[
    "https://beta.toonbr.com",
    "https://api.toonbr.com",
    "https://cdn2.toonbr.com",
];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from ToonBr.";
const MODULE: &str = "toonbr";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.toonbr.com/api/manga/popular?limit=150",
        "https://api.toonbr.com/api/manga/latest?limit=150",
        "https://api.toonbr.com/api/manga?page={page}&limit=150&search={query}",
    ],
    catalog: ["", "slug", "title", "coverImage", ""],
    details: [
        "https://api.toonbr.com/api/manga/{work}",
        "",
        "title",
        "coverImage",
        "description",
        "",
        "status",
        "",
        "",
    ],
    index: [
        "https://api.toonbr.com/api/manga/{work}",
        "/chapters",
        "id",
        "title",
        "chapterNumber",
        "createdAt",
        "",
    ],
    reader: [
        "https://api.toonbr.com/api/chapter/{chapter}",
        "/pages",
        "imageUrl",
        "",
    ],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
