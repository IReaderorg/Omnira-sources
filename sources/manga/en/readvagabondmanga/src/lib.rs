//! Rust adaptation of src/en/readvagabondmanga. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.readvagabondmanga",
    name: "Read Vagabond Manga",
    lang: "en",
    origins: &["https://readbagabondo.com", "https://pub.moleve.net"],
    nsfw: false,
    latest: false,
    direction: "rtl",
    kind: "manga",
    description: "Series and chapter metadata from the public Mihon API.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
