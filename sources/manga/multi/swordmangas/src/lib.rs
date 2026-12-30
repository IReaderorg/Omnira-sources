//! Rust adaptation of src/all/swordmangas. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.swordmangas",
    name: "SwordMangas",
    lang: "multi",
    origins: &["https://swordmangas.com"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Spanish and English editions with free chapter data.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
