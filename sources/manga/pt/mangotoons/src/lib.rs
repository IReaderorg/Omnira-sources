//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/mangotoons (Dto.kt, MangoToons.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.mangotoons";
const NAME: &str = "Mango Toons";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://mangotoons.com";
const ORIGINS: &[&str] = &[
    "https://mangotoons.com",
    "https://api.mangotoons.com",
    "https://cdn.mangotoons.com",
];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Mango Toons.";
const MODULE: &str = "mangotoons";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.mangotoons.com/api/v1/obras?pagina={page}&limite=24&ordenar=populares",
        "https://api.mangotoons.com/api/v1/obras?pagina={page}&limite=24&ordenar=recentes",
        "https://api.mangotoons.com/api/v1/obras?pagina={page}&limite=24&busca={query}",
    ],
    catalog: ["/obras", "id", "nome", "imagem", "/total_paginas"],
    details: [
        "https://api.mangotoons.com/api/v1/obras/{work}",
        "",
        "nome",
        "imagem",
        "descricao",
        "",
        "status",
        "tags",
        "",
    ],
    index: [
        "https://api.mangotoons.com/api/v1/obras/{work}",
        "/capitulos",
        "numero",
        "",
        "numero",
        "published_at",
        "",
    ],
    reader: [
        "https://api.mangotoons.com/api/v1/leitor/obras/{work}/capitulos/{chapter}/manifest",
        "/pages",
        "url",
        "index",
    ],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
