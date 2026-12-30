//! Rust adaptation of src/all/karhscans. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.karhscans",
    name: "Karh Scans",
    lang: "multi",
    origins: &["https://karh.org"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Arabic and English manga catalog with localized genres and chapter lists.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
