//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/manhastro (Manhastro.kt, ManhastroDto.kt, ManhastroFilters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.manhastro";
const NAME: &str = "Manhastro";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://manhastro.net";
const ORIGINS: &[&str] = &["https://manhastro.net", "https://api2.manhastro.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Manhastro.";
const MODULE: &str = "manhastro";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api2.manhastro.net/rank/diario",
        "https://api2.manhastro.net/lancamentos",
        "https://api2.manhastro.net/dados?page={page}&nome={query}",
    ],
    catalog: [
        "/data",
        "manga_id",
        "titulo_brasil|titulo",
        "imagem",
        "/meta/has_more",
    ],
    details: [
        "https://api2.manhastro.net/dados?manga_id={work}",
        "/data/0",
        "titulo_brasil|titulo",
        "imagem",
        "descricao_brasil|descricao",
        "",
        "status",
        "generos",
        "",
    ],
    index: [
        "https://api2.manhastro.net/dados/{work}",
        "/data",
        "capitulo_id",
        "capitulo_nome",
        "",
        "capitulo_data",
        "",
    ],
    reader: [
        "https://api2.manhastro.net/paginas/{chapter}",
        "/data/chapter/data",
        ".",
        "",
    ],
    filters: &[
        ("sort", "Ordenar"),
        ("order", "Direção"),
        ("categoria", "Categoria"),
        ("genero", "Gênero"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
