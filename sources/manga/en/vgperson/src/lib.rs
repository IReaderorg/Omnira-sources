//! Rust adaptation of src/en/vgperson. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.vgperson",
    name: "vgperson",
    lang: "en",
    origins: &["https://vgperson.com", "https://i.imgur.com"],
    nsfw: false,
    latest: false,
    direction: "rtl",
    kind: "manga",
    description: "Manga viewer index, regular chapters and numbered bonuses.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
