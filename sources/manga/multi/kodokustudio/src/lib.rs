//! Rust adaptation of src/all/kodokustudio. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.kodokustudio",
    name: "Kodoku Studio",
    lang: "multi",
    origins: &["https://kodokustudio.com"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Available chapters of Reverend Insanity by translation language.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
