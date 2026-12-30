//! Rust adaptation of src/all/yskcomics. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.yskcomics",
    name: "YSK Comics",
    lang: "multi",
    origins: &["https://www.ysk-comics.com", "https://api.ysk-comics.com"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Arabic and English comics, latest feeds and public chapters.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
