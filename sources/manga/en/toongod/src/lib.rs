//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/toongod (ToonGod.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.toongod",
        name: "ToonGod",
        language: "en",
        origin: "https://www.toongod.org",
        base: "https://www.toongod.org",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            directory: "webtoons",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
