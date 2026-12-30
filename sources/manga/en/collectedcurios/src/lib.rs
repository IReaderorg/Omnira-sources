//! Rust adaptation of src/en/collectedcurios. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.collectedcurios",
    name: "Collected Curios",
    lang: "en",
    origins: &["https://www.collectedcurios.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Sequential Art, Battle Bunnies and Spider and Scorpion by Jolly Jack.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
