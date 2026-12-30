//! Rust adaptation of src/all/kaktustoon. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.kaktustoon",
    name: "Kaktustoon",
    lang: "multi",
    origins: &["https://kaktustoon.com"],
    nsfw: false,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Spanish, Brazilian Portuguese and Turkish long strips with translated pages and ordered tiles.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
