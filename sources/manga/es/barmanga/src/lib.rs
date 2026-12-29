//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/barmanga (BarManga.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.barmanga",
        name: "BarManga",
        language: "es",
        origin: "https://archiviumbar.com",
        base: "https://archiviumbar.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            title: ".breadcrumb > li:last-child > a",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
