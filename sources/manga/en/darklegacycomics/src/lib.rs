//! Rust adaptation of src/en/darklegacycomics. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.darklegacycomics",
    name: "Dark Legacy Comics",
    lang: "en",
    origins: &[
        "https://www.darklegacycomics.com",
        "https://images2.imgbox.com",
    ],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Regular strips and the separately published specials.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
