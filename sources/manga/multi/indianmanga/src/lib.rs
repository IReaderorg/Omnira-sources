//! Rust adaptation of src/all/indianmanga. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.indianmanga",
    name: "IndianManga",
    lang: "multi",
    origins: &["https://indianmanga.com"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "English, Hindi and Hinglish public editions with ordered panels.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
