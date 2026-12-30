//! Rust adaptation of src/all/dbnewhope. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.dbnewhope",
    name: "DB New Hope",
    lang: "multi",
    origins: &["https://dbnewhope.com"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "English, French and Spanish editions, with numbered page navigation.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
