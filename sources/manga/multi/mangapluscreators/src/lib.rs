//! Rust adaptation of Keiyoushi src/all/mangapluscreators. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.mangapluscreators",
    name: "MANGA Plus Creators by SHUEISHA",
    lang: "multi",
    origins: &[
        "https://mangaplus-creators.jp",
        "https://medibang.com",
        "https://assets.mangaplus-creators.jp",
    ],
    nsfw: false,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Creator-submitted manga in English and Spanish.",
};

mod reader;
type Extension = Guest<reader::Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
