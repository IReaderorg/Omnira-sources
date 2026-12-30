//! Rust adaptation of src/all/dokibl. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.dokibl",
    name: "DokiBL",
    lang: "multi",
    origins: &["https://dokibl.com"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "English and Indonesian editions with local search and genre controls.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
