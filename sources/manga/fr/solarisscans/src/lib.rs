//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/solarisscans (Filters.kt, SolarisScans.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.solarisscans";
const NAME: &str = "Solaris Scans";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://solaris-scans.fr";
const ORIGINS: &[&str] = &["https://solaris-scans.fr"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Solaris Scans.";
const MODULE: &str = "solarisscans";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/manga/?sort=popular&catalog_page={page}",
        "/manga/?sort=updated&catalog_page={page}",
        "/manga/?q={query}&catalog_page={page}",
    ],
    cards: [
        ".sd-results .sd-work",
        ".sd-work__link@href",
        ".sd-work__content h3",
        ".sd-work__art img@src",
    ],
    next: "a[href*='catalog_page={next}']",
    prefix: "manga/",
    info: [
        "#sw-work-title",
        ".sw-hero__poster img@src",
        ".sw-about__story, .sw-hero__synopsis",
        "",
        ".sw-status",
        ".sw-hero__genres span:not(.sw-status)",
    ],
    chapters: [
        "article.sw-chapter",
        ".sw-chapter__link@href",
        ".sw-chapter__content h3",
        "",
    ],
    images: [
        ".sr-page img",
        "data-src|data-lazy-src|data-cfsrc|data-manga-src|src",
    ],
    filters: &[
        ("sort", "Trier"),
        ("statuses", "Statuts"),
        ("origin", "Origine"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
