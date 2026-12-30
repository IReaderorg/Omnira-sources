//! Rust adaptation of src/fr/universotakust and lib-multisrc/crunchyscanst. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.fr.universotakust",
    name: "Univers Otaku (unoriginal)",
    lang: "fr",
    origins: &["https://univers-otaku.st"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Catalogue et lecture des chapitres publics de univers-otaku.st.",
};

#[derive(Default)]
struct Provider;

impl mihon_crunchyscanst::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_crunchyscanst::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
