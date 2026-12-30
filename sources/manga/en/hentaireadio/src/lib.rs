//! Rust adaptation of src/en/hentaireadio and lib-multisrc/hentaireadio. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.hentaireadio",
    name: "HentaiRead.io",
    lang: "en",
    origins: &["https://hentairead.io"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Illustrated series and chapter lists from hentairead.io.",
};

#[derive(Default)]
struct Provider;

impl mihon_hentaireadio::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_hentaireadio::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
