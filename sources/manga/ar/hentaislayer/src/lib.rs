//! Rust adaptation of src/ar/hentaislayer and lib-multisrc/fuzzydoodle. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.ar.hentaislayer",
    name: "Hentai Slayer",
    lang: "ar",
    origins: &["https://hentaislayer.net"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Illustrated series and chapters from hentaislayer.net.",
};

#[derive(Default)]
struct Provider;

impl mihon_html::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const LAYOUT: mihon_html::Layout = mihon_html::Layout::Fuzzy;
}

type Extension = Guest<mihon_html::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
