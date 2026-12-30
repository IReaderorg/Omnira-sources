//! Rust adaptation of src/en/dankefurslesen and lib-multisrc/guya. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.dankefurslesen",
    name: "Danke fürs Lesen",
    lang: "en",
    origins: &["https://danke.moe"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Manga editions and scanlation groups from the public Guya reader API.",
};

#[derive(Default)]
struct Provider;

impl mihon_guya::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_guya::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
