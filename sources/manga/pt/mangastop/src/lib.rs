//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/mangastop (Dto.kt, Filters.kt, MangaStop.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.mangastop";
const NAME: &str = "Manga Stop";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://mangastop.net";
const ORIGINS: &[&str] = &["https://mangastop.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Manga Stop.";
const MODULE: &str = "mangastop";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/wp-json/mangastop/v1/mais-populares?pagina={page}&por_pagina=24",
        "/wp-json/mangastop/v1/recentes?pagina={page}&por_pagina=24",
        "/wp-json/mangastop/v1/busca?q={query}&tipo=obras&pagina={page}&por_pagina=24",
    ],
    catalog: ["/mangas", "id", "titulo", "thumbnail", "mangastop"],
    details: [
        "/wp-json/mangastop/v1/obra/{work}",
        "",
        "titulo",
        "capa_url",
        "sinopse",
        "autor|artista",
        "status",
        "generos",
        "nome",
    ],
    index: [
        "/wp-json/mangastop/v1/obra/{work}",
        "/capitulos",
        "id",
        "titulo_post",
        "numero",
        "data_publicacao",
        "",
    ],
    reader: [
        "/wp-json/mangastop/v1/leitor/{chapter}",
        "/imagens",
        "url",
        "",
    ],
    filters: &[("tipo", "Tipo"), ("_genero", "Gênero (slug)")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
