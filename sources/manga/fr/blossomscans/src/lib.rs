//! Rust adaptation of src/fr/blossomscans and lib-multisrc/blossomscans. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.fr.blossomscans",
    name: "Blossom Scans",
    lang: "fr",
    origins: &["https://blossom-scans.fr"],
    nsfw: false,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Catalogue et chapitres gratuits de blossom-scans.fr.",
};

#[derive(Default)]
struct Provider;

impl mihon_blossomscans::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_blossomscans::Family<Provider>, 4>;
omnira_source_sdk::export_extended_source!(Extension);
