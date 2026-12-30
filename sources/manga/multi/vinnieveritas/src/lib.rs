//! Rust adaptation of src/all/vinnieVeritas. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.vinnieveritas",
    name: "Vinnie Veritas - CCC",
    lang: "multi",
    origins: &["https://ccc.vinnieveritas.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "The CCC comic archive in English and Spanish.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
