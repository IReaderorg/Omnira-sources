//! Rust adaptation of src/fr/noblescans and lib-multisrc/blossomscans. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.fr.noblescans",
    name: "Noble Scans",
    lang: "fr",
    origins: &["https://noble-scans.com"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Catalogue et chapitres gratuits de noble-scans.com.",
};

#[derive(Default)]
struct Provider;

impl mihon_blossomscans::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_blossomscans::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
