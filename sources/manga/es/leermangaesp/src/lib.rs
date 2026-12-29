//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/leermangaesp (Dto.kt, Filters.kt, LeerMangaEsp.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.leermangaesp";
const NAME: &str = "LeerMangaEsp";
const LANGUAGE: &str = "es";
const SITE: &str = "https://mangalect.org";
const ORIGINS: &[&str] = &["https://mangalect.org", "https://images.mangalect.org"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from LeerMangaEsp.";
const MODULE: &str = "leermangaesp";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/",
        "/api/latest_chapters_with_dates/",
        "/api/buscar_mangas/?page={page}&page_size=20",
    ],
    cards: ["script#ssr-trends-data", "slug", "titulo", "portada"],
    next: "",
    prefix: "info/",
    info: [
        "h1.manga-title",
        "img.manga-cover@src",
        "#synopsis-text",
        "",
        "#info-block .status-text",
        "#info-generos .genero-item",
    ],
    chapters: [
        "#chapter-list a.chapter-link[data-chapter]",
        "@href",
        ".chapter-title",
        ".chapter-date",
    ],
    images: ["#cascade-view img.manga-image", "src"],
    filters: &[
        ("tipo", "Tipo"),
        ("generos", "Géneros"),
        ("capitulos", "Capítulos"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
