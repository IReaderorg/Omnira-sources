//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/toones (Toones.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.toones",
        name: "Toon-es",
        language: "es",
        origin: "https://toon-es.com",
        base: "https://toon-es.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara::default()
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
