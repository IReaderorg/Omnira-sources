//! Rust adaptation of src/all/ithinkilikeyou. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.ithinkilikeyou",
    name: "I Think I Like You",
    lang: "multi",
    origins: &["https://ithinkilikeyou.net"],
    nsfw: true,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Public series and unlocked chapters from I Think I Like You.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
