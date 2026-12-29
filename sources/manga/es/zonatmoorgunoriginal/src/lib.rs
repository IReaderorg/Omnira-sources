//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/zonatmoorgunoriginal (Dto.kt, Filters.kt, ZonaTmoOrgUnoriginal.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.zonatmoorgunoriginal";
const NAME: &str = "ZonaTMO.org (unoriginal)";
const LANGUAGE: &str = "es";
const SITE: &str = "https://zonatmo.org";
const ORIGINS: &[&str] = &["https://zonatmo.org"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from ZonaTMO.org (unoriginal).";
const MODULE: &str = "zonatmoorgunoriginal";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/biblioteca?title=&_pg=1&page={page}",
        "/ultimas-subidas?page={page}",
        "/biblioteca?title={query}&_pg=1&page={page}",
    ],
    cards: [
        "#library-grid .element",
        "a[href*='/library/']@href",
        ".thumbnail-title h4@title",
        "img.cover-bg-img@src",
    ],
    next: "a[rel=next]",
    prefix: "library/",
    info: [
        "h1.zt-hd__title",
        ".zt-hd__cover img@src",
        "#manga-synopsis",
        ".zt-hd__facts a[href*='filter_by=artist']",
        ".zt-hd__state",
        ".zt-hd__kicker > :not(.zt-hd__state), a.zt-hd__genre",
    ],
    chapters: [
        "li.upload-link",
        ".chapter-detail a[href*='/view_uploads/']",
        "@data-chapter-number",
        ".text-muted.small",
    ],
    images: ["#reader-wrap img.reader-image", "src"],
    filters: &[
        ("filter_by", "Buscar por"),
        ("order_item", "Ordenar"),
        ("order_dir", "Dirección"),
        ("type", "Tipo"),
        ("demography", "Demografía"),
        ("status", "Estado"),
        ("genders[]", "Géneros"),
        ("exclude_genders[]", "Excluir"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
