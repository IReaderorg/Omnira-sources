//! Rust adaptation of src/pt/universohentai and lib-multisrc/gattsu. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.pt.universohentai",
    name: "Universo Hentai",
    lang: "pt",
    origins: &["https://universohentai.com"],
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
    const UNIVERSO: bool = true;
}

type Extension = Guest<mihon_gattsu::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
