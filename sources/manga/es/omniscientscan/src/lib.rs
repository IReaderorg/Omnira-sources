//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/omniscientscan (Filters.kt, OmniscientScan.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.omniscientscan";
const NAME: &str = "Omniscient Scan";
const LANGUAGE: &str = "es";
const SITE: &str = "https://omniscan.site";
const ORIGINS: &[&str] = &["https://omniscan.site"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Omniscient Scan.";
const MODULE: &str = "omniscientscan";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/biblioteca", "/biblioteca", "/biblioteca"],
    cards: [
        "article.lbx-card[data-kind=serie]",
        ".lbx-info h3 a@href",
        ".lbx-info h3 a",
        ".lbx-cover img@src",
    ],
    next: "",
    prefix: "obra/",
    info: [
        "h1.fx-title",
        ".fx-cover img.cover@src",
        "#fxSynText",
        "",
        "",
        "",
    ],
    chapters: [
        "#chapterList a.chapter",
        "@href",
        ".chapter-copy strong",
        ".chapter-date@title",
    ],
    images: ["#readerImages img[data-file]", "src"],
    filters: &[
        ("_sort", "Orden (recent, visits, chapters, az, za)"),
        ("tipo", "Tipo"),
        ("estado", "Estado"),
        ("genero", "Género"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
