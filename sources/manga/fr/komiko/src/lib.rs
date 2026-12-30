//! Rust adaptation of src/fr/komiko and lib-multisrc/komiko. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.fr.komiko",
    name: "Komiko",
    lang: "fr",
    origins: &["https://www.komiko.io", "https://api.komiko.io"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Catalogue et extraits gratuits de www.komiko.io.",
};

#[derive(Default)]
struct Provider;

impl mihon_komiko::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const VERSION: &'static str = "v2";
    const EBOOK: bool = true;
}

type Extension = Guest<mihon_komiko::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
