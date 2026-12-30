//! Rust adaptation of src/all/onepiecefans. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.onepiecefans",
    name: "One Piece Fans",
    lang: "multi",
    origins: &["https://one-piece-fans2.com"],
    nsfw: false,
    latest: false,
    direction: "rtl",
    kind: "manga",
    description: "English and Spanish editions grouped by translation team.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
