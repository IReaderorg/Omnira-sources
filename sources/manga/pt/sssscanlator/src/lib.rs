//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/sssscanlator (Dto.kt, Filters.kt, YomuComics.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.sssscanlator";
const NAME: &str = "Yomu Comics";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://yomu.com.br";
const ORIGINS: &[&str] = &["https://yomu.com.br", "https://yomu.tauruus.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Yomu Comics.";
const MODULE: &str = "sssscanlator";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://yomu.tauruus.com/list?page={page}&sort=popular",
        "https://yomu.tauruus.com/list?page={page}&sort=newest",
        "https://yomu.tauruus.com/list?page={page}&q={query}",
    ],
    catalog: ["/series", "slug", "title", "cover", "/hasNextPage"],
    details: [
        "https://yomu.tauruus.com/manga/{work}",
        "",
        "title",
        "cover",
        "description",
        "author|artist",
        "status",
        "genres",
        "",
    ],
    index: [
        "https://yomu.tauruus.com/manga/{work}",
        "/chapters",
        "number",
        "title",
        "number",
        "releaseAt|releaseDate",
        "",
    ],
    reader: [
        "https://yomu.tauruus.com/chapter/{work}/{chapter}",
        "/pages",
        ".",
        "",
    ],
    filters: &[
        ("sort", "Ordem"),
        ("genre", "Gênero"),
        ("type", "Tipo"),
        ("status", "Status"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
