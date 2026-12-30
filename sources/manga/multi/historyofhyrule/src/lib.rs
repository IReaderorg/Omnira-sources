//! Rust adaptation of src/all/historyofhyrule. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.historyofhyrule",
    name: "History of Hyrule",
    lang: "multi",
    origins: &["https://historyofhyrule.com"],
    nsfw: true,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Publication categories, editions and language versions indexed by History of Hyrule.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
