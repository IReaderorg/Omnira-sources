//! Rust adaptation of src/ca/fansubscat and lib-multisrc/fansubscat. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.ca.fansubscat",
    name: "Fansubs.cat",
    lang: "ca",
    origins: &["https://manga.fansubs.cat", "https://api.fansubs.cat"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Manga en català de manga.fansubs.cat.",
};

#[derive(Default)]
struct Provider;

impl mihon_fansubscat::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_fansubscat::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
