//! Rust adaptation of src/all/mayotune. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.mayotune",
    name: "MayoTune",
    lang: "multi",
    origins: &["https://mayochuu.xyz"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "English and Japanese editions of Masakuni Igarashi’s series.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
