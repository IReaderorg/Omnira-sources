//! Rust adaptation of src/pt/hentaiseason and lib-multisrc/gattsu. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.pt.hentaiseason",
    name: "Hentai Season",
    lang: "pt",
    origins: &["https://hentaiseason.com"],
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
