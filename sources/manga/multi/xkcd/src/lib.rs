//! Rust adaptation of src/all/xkcd. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.xkcd",
    name: "xkcd",
    lang: "multi",
    origins: &[
        "https://xkcd.com",
        "https://es.xkcd.com",
        "https://xkcd.tw",
        "https://xkcd.lapin.org",
        "https://xkcd.ru",
    ],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Archive and translated static comics by Randall Munroe.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
