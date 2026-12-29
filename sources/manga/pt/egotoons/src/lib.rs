//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/egotoons (Dto.kt, EgoToons.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.egotoons";
const NAME: &str = "Ego Toons";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://egotoons.com";
const ORIGINS: &[&str] = &["https://egotoons.com", "https://api.egotoons.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Ego Toons.";
const MODULE: &str = "egotoons";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/obras.js?pagina={page}&limite=24&ordenarPor=populares",
        "/api/obras.js?pagina={page}&limite=24&ordenarPor=recentes",
        "/api/obras.js?pagina={page}&limite=24&busca={query}",
    ],
    catalog: ["/obras", "id", "nome", "imagem", "/pagination/hasNextPage"],
    details: [
        "/api/obras/{work}",
        "/obra",
        "nome",
        "imagem",
        "descricao",
        "",
        "status_nome",
        "tags",
        "nome",
    ],
    index: [
        "/api/obras/{work}/capitulos.js?pagina={page}&limite=80&ordenar=desc&fields=list",
        "/capitulos",
        "numero_key|numero",
        "titulo|nome",
        "numero",
        "criado_em",
        "/pagination/totalPaginas",
    ],
    reader: [
        "/api/obras/{work}/capitulos/{chapter}/index.js",
        "/capitulo",
        "id",
        "",
    ],
    filters: &[
        ("ordenarPor", "Ordem"),
        ("formato_id", "Formato"),
        ("status_id", "Status"),
        ("tag_ids", "Tags"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
