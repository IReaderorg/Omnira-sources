//! Rust adaptation of src/all/mangaplustv. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.mangaplustv",
    name: "MANGA Plus TV (unoriginal)",
    lang: "multi",
    origins: &["https://mangaplus.shueisha.tv"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Language-specific editions, advanced filters and chapter pages.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
