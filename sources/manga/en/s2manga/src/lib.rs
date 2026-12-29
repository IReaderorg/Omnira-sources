//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/s2manga (S2Manga.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.s2manga",
        name: "S2Manga",
        language: "en",
        origin: "https://s2read.com",
        base: "https://s2read.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara::default()
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
