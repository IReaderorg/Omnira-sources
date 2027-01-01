//! Rust adaptation of src/all/holonometria. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.holonometria",
    name: "HOLONOMETRIA",
    lang: "multi",
    origins: &["https://holoearth.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "HOLONOMETRIA manga in Japanese, English and Indonesian.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 5>;
omnira_source_sdk::export_extended_source!(Extension);
