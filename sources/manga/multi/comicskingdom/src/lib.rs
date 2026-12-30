//! Rust adaptation of src/all/comicskingdom. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.comicskingdom",
    name: "Comics Kingdom",
    lang: "multi",
    origins: &["https://wp.comicskingdom.com"],
    nsfw: false,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "English and Spanish syndicated strips, grouped into reading batches or individual dates.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
