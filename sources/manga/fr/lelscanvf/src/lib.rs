//! Rust adaptation of src/fr/lelscanvf and lib-multisrc/fuzzydoodle. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.fr.lelscanvf",
    name: "Lelscan-VF",
    lang: "fr",
    origins: &["https://www.lelscanfr.com"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Illustrated series and chapters from www.lelscanfr.com.",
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
