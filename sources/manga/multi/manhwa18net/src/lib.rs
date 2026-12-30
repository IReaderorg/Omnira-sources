//! Rust adaptation of src/all/manhwa18net. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.manhwa18net",
    name: "Manhwa18.Net",
    lang: "multi",
    origins: &["https://manhwa18.net"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "English mature works with public page data and lazy images.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
