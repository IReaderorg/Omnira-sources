//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/minuscreators (Dto.kt, Filters.kt, MinusCreators.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.minuscreators";
const NAME: &str = "Minus Creators";
const LANGUAGE: &str = "es";
const SITE: &str = "https://minuscreators.com";
const ORIGINS: &[&str] = &["https://minuscreators.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Minus Creators.";
const MODULE: &str = "minuscreators";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/buscar.php?limite=50&pagina={page}&idiomaInterfaz=ES&orden=populares",
        "/api/capitulos_recientes.php?contexto=home&idiomaInterfaz=ES",
        "/api/buscar.php?limite=50&pagina={page}&idiomaInterfaz=ES&buscar={query}",
    ],
    catalog: [
        "/obras",
        "obraId|id",
        "tituloObra|titulo",
        "portada",
        "minus",
    ],
    details: [
        "/api/obra_preview.php?id={work}&idioma=ES",
        "/obra",
        "titulo",
        "portada",
        "descripcion",
        "autor",
        "",
        "genero",
        "",
    ],
    index: [
        "/api/obra_preview.php?id={work}&idioma=ES",
        "/obra/capitulos",
        "numeroCapitulo",
        "titulo",
        "numeroCapitulo",
        "creadoEn",
        "",
    ],
    reader: [
        "/api/obra_detalle.php?id={work}&capitulo={chapter}&idioma=ES",
        "/obra/paginas",
        "imagen",
        "",
    ],
    filters: &[
        ("orden", "Orden"),
        ("tipo", "Tipo"),
        ("genero", "Género"),
        ("nsfw", "NSFW"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
