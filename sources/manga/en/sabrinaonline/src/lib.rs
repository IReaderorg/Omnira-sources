//! Rust adaptation of src/en/sabrinaonline. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.sabrinaonline",
    name: "Sabrina Online",
    lang: "en",
    origins: &["https://www.sabrina-online.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Strip archive organized by section and year.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
