//! Rust adaptation of Keiyoushi src/all/zazhimi. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.zazhimi",
    name: "杂志迷",
    lang: "multi",
    origins: &[
        "https://android2026.zazhimi.net",
        "https://img2020.zazhimi.net",
    ],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Magazine issues from the Zazhimi catalog.",
};

mod reader;
type Extension = Guest<reader::Provider, 1>;
omnira_source_sdk::export_extended_source!(Extension);
