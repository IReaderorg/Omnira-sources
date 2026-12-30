//! Rust adaptation of src/all/sandraandwoo. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.sandraandwoo",
    name: "Sandra and Woo",
    lang: "multi",
    origins: &["https://www.sandraandwoo.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Sandra and Woo by Oliver Knörzer and Powree in English and German.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
