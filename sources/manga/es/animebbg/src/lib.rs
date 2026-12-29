//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/animebbg (AnimeBbg.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.animebbg";
const NAME: &str = "AnimeBbg";
const LANGUAGE: &str = "es";
const SITE: &str = "https://animebbg.net";
const ORIGINS: &[&str] = &["https://animebbg.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from AnimeBbg.";
const MODULE: &str = "animebbg";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/obras/buscar/?order=follows&page={page}",
        "/obras/?order=updated&page={page}",
        "/obras/buscar/?q={query}&page={page}",
    ],
    cards: [
        ".abbgBib-row, .search-comic",
        "a.abbgBib-row-link, a.search-comic-link@href",
        "a.abbgBib-row-link, a.search-comic-link",
        "img@src",
    ],
    next: "a.pageNav-jump--next",
    prefix: "obras/",
    info: [
        "h1.abbgFicha-title",
        ".abbgFicha-cover img@src",
        ".abbgFicha-synopsis .bbWrapper",
        ".abbgFicha-author .abbgCredit-pair a",
        ".abbgFicha-badges .abbgChip--status",
        ".abbgFicha-badges .abbgChip:not(.abbgChip--status), .abbgFicha-chips a",
    ],
    chapters: [
        "li.abbgChRow",
        "a.abbgChRow-link@href",
        ".abbgChRow-num",
        "time.abbgChRow-time@datetime",
    ],
    images: ["img.abbgReader-img", "src"],
    filters: &[
        ("order", "Ordenar"),
        ("origins[]", "Origen"),
        ("demo[]", "Demografía"),
        ("status[]", "Estado"),
        ("genres[]", "Género"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
