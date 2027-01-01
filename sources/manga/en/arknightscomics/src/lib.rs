//! Rust adaptation of src/en/arknightscomics. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.arknightscomics",
    name: "Arknights Comics",
    lang: "en",
    origins: &[
        "https://arknights.global",
        "https://webusstatic.yo-star.com",
    ],
    nsfw: false,
    latest: false,
    direction: "rtl",
    kind: "manga",
    description: "English comic archive with named series and chapter-specific artwork.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
