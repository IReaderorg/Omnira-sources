//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/hizomanga (Hizomanga.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ar.hizomanga",
        name: "Hizo Manga",
        language: "ar",
        origin: "https://hizomanga.net",
        base: "https://hizomanga.net",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "serie",
            title: "div.manga-title > h2",
            status: ".manga-status",
            summary: ".manga-excerpt .excerpt-content:not(:empty)",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
