//! Rust adaptation of src/all/d9comics. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.d9comics",
    name: "D9 Comics",
    lang: "multi",
    origins: &["https://d9comics.com"],
    nsfw: false,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Public D9 Comics series and individual issues in three languages.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
