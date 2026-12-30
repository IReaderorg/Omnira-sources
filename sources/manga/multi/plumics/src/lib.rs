//! Rust adaptation of src/all/plumics. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.plumics",
    name: "Plumics",
    lang: "multi",
    origins: &["https://plumics.com"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "French, English and Spanish Pro and Starter projects, single works and public chapters.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
