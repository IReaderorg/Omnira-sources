//! Rust adaptation of src/en/orionscans and lib-multisrc/iken. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.orionscans",
    name: "Orion Scans",
    lang: "en",
    origins: &["https://orion-scans.com", "https://api.orion-scans.com"],
    nsfw: false,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Public illustrated series and free chapters from orion-scans.com.",
};

#[derive(Default)]
struct Provider;

impl mihon_iken::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const HTML: bool = false;
    const NOVEL_INDEX: bool = false;
    const FILENAME_ORDER: bool = false;
    const PER_PAGE: u32 = 18;
}

type Extension = Guest<mihon_iken::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
