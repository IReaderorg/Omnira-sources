//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/ruyamanga (RuyaManga.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.ruyamanga",
        name: "Rüya Manga",
        language: "tr",
        origin: "https://www.ruyamanga2.com",
        base: "https://www.ruyamanga2.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            manga_only: false,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
