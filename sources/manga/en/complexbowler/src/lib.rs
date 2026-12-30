//! Rust adaptation of src/en/complexbowler. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.complexbowler",
    name: "Complex Bowler",
    lang: "en",
    origins: &[
        "https://complexbowler.neocities.org",
        "https://imgchest.com",
    ],
    nsfw: false,
    latest: false,
    direction: "rtl",
    kind: "manga",
    description: "Local project archive and externally hosted Imgchest chapters.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
