//! Rust adaptation of src/fr/hotmanga and lib-multisrc/komiko. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.fr.hotmanga",
    name: "Hot Manga",
    lang: "fr",
    origins: &["https://www.hot-manga.fr", "https://api.hot-manga.fr"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Catalogue et extraits gratuits de www.hot-manga.fr.",
};

#[derive(Default)]
struct Provider;

impl mihon_komiko::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const VERSION: &'static str = "v1";
    const EBOOK: bool = false;
}

type Extension = Guest<mihon_komiko::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
