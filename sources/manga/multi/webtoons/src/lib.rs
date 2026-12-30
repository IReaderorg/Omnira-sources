//! Rust adaptation of src/all/webtoons. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.webtoons",
    name: "Webtoons.com",
    lang: "multi",
    origins: &[
        "https://www.webtoons.com",
        "https://m.webtoons.com",
        "https://webtoon-phinf.pstatic.net",
    ],
    nsfw: true,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Originals and Canvas with anonymous static viewer pages only.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
