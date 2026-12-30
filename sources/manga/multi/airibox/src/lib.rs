//! Rust adaptation of src/all/airibox. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.airibox",
    name: "Airibox",
    lang: "multi",
    origins: &["https://airibox.top"],
    nsfw: true,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Mature single-post galleries with keyword and archive paging.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
