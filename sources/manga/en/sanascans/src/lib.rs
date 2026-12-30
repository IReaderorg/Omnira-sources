//! Rust adaptation of src/en/sanascans and lib-multisrc/iken. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.sanascans",
    name: "Sana Scans",
    lang: "en",
    origins: &["https://sanascans.com", "https://api.sanascans.com"],
    nsfw: false,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Public illustrated series and free chapters from sanascans.com.",
};

#[derive(Default)]
struct Provider;

impl mihon_iken::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const HTML: bool = false;
    const NOVEL_INDEX: bool = false;
    const FILENAME_ORDER: bool = true;
    const PER_PAGE: u32 = 30;
}

type Extension = Guest<mihon_iken::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
