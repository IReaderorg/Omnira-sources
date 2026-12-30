//! Public reading subset of Keiyoushi src/all/comicfury. See NOTICE.
use mihon_illustrated::{Guest, Site};

mod reader;

static SITE: Site = Site {
    id: "org.omnira.multi.comicfury",
    name: "Comic Fury",
    lang: "multi",
    origins: &["https://comicfury.com"],
    nsfw: true,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Public image comics in fourteen catalog editions. Content warnings require a separate decision on the site.",
};

type Extension = Guest<reader::Provider, 1>;
omnira_source_sdk::export_extended_source!(Extension);
