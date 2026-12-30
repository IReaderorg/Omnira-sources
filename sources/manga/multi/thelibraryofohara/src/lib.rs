//! Rust adaptation of src/all/thelibraryofohara. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.thelibraryofohara",
    name: "The Library of Ohara",
    lang: "multi",
    origins: &["https://thelibraryofohara.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Category archives with localized Return to the Reverie editions.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
