//! Rust adaptation of src/all/peppercarrot. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.peppercarrot",
    name: "Pepper&Carrot",
    lang: "multi",
    origins: &["https://www.peppercarrot.com"],
    nsfw: false,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Pepper&Carrot and Mini Fantasy Theater by David Revoy, with community translations and artwork.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
