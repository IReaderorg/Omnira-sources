//! Rust adaptation of src/pt/hentaitokyo and lib-multisrc/gattsu. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.pt.hentaitokyo",
    name: "Hentai Tokyo",
    lang: "pt",
    origins: &["https://hentaitokyo.net"],
    nsfw: true,
    latest: false,
    direction: "rtl",
    kind: "manga",
    description: "Publicações e galerias públicas para adultos.",
};

#[derive(Default)]
struct Provider;

impl mihon_gattsu::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const UNIVERSO: bool = false;
}

type Extension = Guest<mihon_gattsu::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
