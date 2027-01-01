//! Rust adaptation of src/en/honkaiimpact. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.honkaiimpact",
    name: "Honkai Impact 3rd",
    lang: "en",
    origins: &[
        "https://manga.honkaiimpact3.com",
        "https://act-webstatic.hoyoverse.com",
    ],
    nsfw: false,
    latest: false,
    direction: "rtl",
    kind: "manga",
    description: "English book index, chapter list and original comic images.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
