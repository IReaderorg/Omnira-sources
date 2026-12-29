//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/manhwaweb (Dto.kt, Filters.kt, ManhwaWeb.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.manhwaweb";
const NAME: &str = "ManhwaWeb";
const LANGUAGE: &str = "es";
const SITE: &str = "https://manhwaweb.com";
const ORIGINS: &[&str] = &["https://manhwaweb.com", "https://api.manhwaweb.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from ManhwaWeb.";
const MODULE: &str = "manhwaweb";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.manhwaweb.com/manhwa/nuevos",
        "https://api.manhwaweb.com/latest/new-manhwa",
        "https://api.manhwaweb.com/manhwa/library?buscar={query}&page={zero}",
    ],
    catalog: [
        "/data",
        "real_id|id_rel|link",
        "the_real_name|name_manhwa|name",
        "_imagen|img|imagen",
        "/next",
    ],
    details: [
        "https://api.manhwaweb.com/manhwa/see/{work}",
        "",
        "name_esp",
        "_imagen",
        "_sinopsis",
        "autor|artista",
        "_status",
        "_categoris",
        "",
    ],
    index: [
        "https://api.manhwaweb.com/manhwa/see/{work}",
        "/chapters",
        "link",
        "",
        "chapter",
        "create",
        "",
    ],
    reader: [
        "https://api.manhwaweb.com/chapters/see_new/{chapter}",
        "/img",
        ".",
        "",
    ],
    filters: &[
        ("tipo", "Tipo"),
        ("demografia", "Demografía"),
        ("estado", "Estado"),
        ("generes", "Géneros"),
        ("order_item", "Ordenar"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
