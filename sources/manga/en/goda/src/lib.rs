//! Rust adaptation of src/en/goda and lib-multisrc/goda. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.goda",
    name: "Goda",
    lang: "en",
    origins: &["https://manhuascans.org"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Illustrated series and chapters from manhuascans.org.",
};

#[derive(Default)]
struct Provider;

impl mihon_html::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const LAYOUT: mihon_html::Layout = mihon_html::Layout::Goda;
}

type Extension = Guest<mihon_html::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
