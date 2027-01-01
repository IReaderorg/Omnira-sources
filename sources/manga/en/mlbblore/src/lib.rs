//! Rust adaptation of src/en/mlbblore. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.mlbblore",
    name: "MLBB Lore Comics",
    lang: "en",
    origins: &[
        "https://play.mobilelegends.com",
        "https://api.mobilelegends.com",
        "https://akmweb.youngjoygame.com",
    ],
    nsfw: false,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "English lore comic albums and public comic pages.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
