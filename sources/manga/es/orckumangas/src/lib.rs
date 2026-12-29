//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/orckumangas (Filters.kt, OrckuMangas.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.orckumangas";
const NAME: &str = "OrckuMangas";
const LANGUAGE: &str = "es";
const SITE: &str = "https://orckumangas.com";
const ORIGINS: &[&str] = &["https://orckumangas.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from OrckuMangas.";
const MODULE: &str = "orckumangas";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/biblioteca?page={page}&sort=vistas",
        "/",
        "/biblioteca?page={page}&search={query}",
    ],
    cards: [
        "ul.grid li a[href*='ficha?id=']",
        "@href",
        "span.truncate",
        "img@src",
    ],
    next: "a[rel=next]",
    prefix: "ficha?id=",
    info: [
        "main#contenido h1",
        "section[data-ficha] img@src",
        "#syn",
        "",
        "",
        "a[href*='biblioteca?genre=']",
    ],
    chapters: [
        "ul#chList li[id^=ch-] a[href*='capitulo?id=']",
        "@href",
        "span.font-semibold",
        "span.text-ink-dim",
    ],
    images: ["main img[data-pagina]", "src"],
    filters: &[
        ("sort", "Ordenar por"),
        ("genre", "Género"),
        ("type", "Tipo"),
        ("status", "Estado"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
