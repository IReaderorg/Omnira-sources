//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/bunmanga (BunManga.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.bunmanga",
        name: "Bun Manga",
        language: "en",
        origin: "https://bunmanga.com",
        base: "https://bunmanga.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            route: "bunmanga",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
