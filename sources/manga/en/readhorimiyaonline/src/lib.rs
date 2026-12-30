//! Rust adaptation of src/en/readhorimiyaonline. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.readhorimiyaonline",
    name: "Read Horimiya Online",
    lang: "en",
    origins: &["https://read-horimiya.online"],
    nsfw: false,
    latest: false,
    direction: "rtl",
    kind: "manga",
    description: "Single series, chapters and full-size images from the series index.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
