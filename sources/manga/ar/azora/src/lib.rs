//! Rust adaptation of src/ar/azora and lib-multisrc/iken. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.ar.azora",
    name: "Azora",
    lang: "ar",
    origins: &["https://azorafly.com", "https://api.azorafly.com"],
    nsfw: false,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Public illustrated series and free chapters from azorafly.com.",
};

#[derive(Default)]
struct Provider;

impl mihon_iken::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const HTML: bool = true;
    const NOVEL_INDEX: bool = false;
    const FILENAME_ORDER: bool = false;
    const PER_PAGE: u32 = 18;
}

type Extension = Guest<mihon_iken::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
