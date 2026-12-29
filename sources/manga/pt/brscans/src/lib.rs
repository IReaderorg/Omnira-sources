//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/brscans (BRScans.kt, Dto.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.brscans";
const NAME: &str = "BRScans";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://brscans.vercel.app";
const ORIGINS: &[&str] = &[
    "https://brscans.vercel.app",
    "https://3wzrvo9ltl.execute-api.sa-east-1.amazonaws.com",
];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from BRScans.";
const MODULE: &str = "brscans";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://3wzrvo9ltl.execute-api.sa-east-1.amazonaws.com/dev/manhwas/top/",
        "https://3wzrvo9ltl.execute-api.sa-east-1.amazonaws.com/dev/manhwas/?page={page}",
        "https://3wzrvo9ltl.execute-api.sa-east-1.amazonaws.com/dev/manhwas/search/?query={query}",
    ],
    catalog: ["/results", "id", "title", "thumbnail/original", "next"],
    details: [
        "https://3wzrvo9ltl.execute-api.sa-east-1.amazonaws.com/dev/manhwas/{work}/",
        "",
        "title",
        "thumbnail/original",
        "description",
        "",
        "status",
        "",
        "",
    ],
    index: [
        "https://3wzrvo9ltl.execute-api.sa-east-1.amazonaws.com/dev/manhwas/{work}/",
        "/chapters",
        "id",
        "title",
        "",
        "created_at",
        "",
    ],
    reader: [
        "https://3wzrvo9ltl.execute-api.sa-east-1.amazonaws.com/dev/chapters/{chapter}/",
        "/pages",
        "images/translated",
        "",
    ],
    filters: &[],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
