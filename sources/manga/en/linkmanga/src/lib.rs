//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/linkmanga (LinkManga.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.linkmanga",
        name: "LinkManga",
        language: "en",
        origin: "https://linkmanga.com",
        base: "https://linkmanga.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara::default()
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
