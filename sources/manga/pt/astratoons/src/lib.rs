//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/astratoons (Astratoons.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.astratoons";
const NAME: &str = "Astratoons";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://astratoons.com";
const ORIGINS: &[&str] = &["https://astratoons.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Astratoons.";
const MODULE: &str = "astratoons";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/manga/todos/?page={page}&ordem=vistas",
        "/manga/todos/?page={page}&ordem=atualizadas",
        "/manga/todos/?page={page}&q={query}",
    ],
    cards: ["article", "h2 a@href", "h2 a", "img@src"],
    next: "nav[aria-label='Paginação'] a[aria-label='Próxima']",
    prefix: "",
    info: [
        "h1",
        "img[alt$=Capa]@src",
        "[data-sinopse-texto]",
        "",
        "",
        "h1 ~ div a[href*='genero=']",
    ],
    chapters: [
        "a[data-link-cap]",
        "@href",
        "p.font-semibold span.truncate",
        "",
    ],
    images: ["#leitor [data-paginas] img", "src"],
    filters: &[
        ("ordem", "Ordenar por"),
        ("tipo", "Tipo"),
        ("status", "Status"),
        ("genero", "Gênero"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
