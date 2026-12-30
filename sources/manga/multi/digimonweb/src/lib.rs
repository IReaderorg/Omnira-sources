//! Rust adaptation of src/all/digimonweb. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.digimonweb",
    name: "Digimon Web",
    lang: "multi",
    origins: &["https://digimon.net"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Digimon Web comics, Dreamers and Japanese award entries.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
