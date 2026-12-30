//! Rust adaptation of src/all/jagodibuja. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.jagodibuja",
    name: "Jago Dibuja",
    lang: "multi",
    origins: &["https://jagodibuja.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Jago’s English and Spanish webcomic archives.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
