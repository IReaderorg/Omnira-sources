//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/plumacomics (Dto.kt, PlumaComics.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.plumacomics";
const NAME: &str = "Pluma Comics";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://plumacomics.cloud";
const ORIGINS: &[&str] = &["https://plumacomics.cloud"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Pluma Comics.";
const MODULE: &str = "plumacomics";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/obras?page={page}&sort=popular",
        "/api/obras?page={page}",
        "/api/obras?page={page}&q={query}",
    ],
    catalog: ["/series", "slug", "title", "coverPath", "/totalPages"],
    details: [
        "/title/{work}",
        "",
        "title",
        "cover",
        "description",
        "",
        "",
        "genres",
        "",
    ],
    index: [
        "/title/{work}",
        "/chapters",
        "id",
        "title",
        "number",
        "publishedAt",
        "",
    ],
    reader: ["/api/viewer/bootstrap?c={chapter}", "/pages", "u", "i"],
    filters: &[("sort", "Ordem"), ("genre", "Gênero")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
