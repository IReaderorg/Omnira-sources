//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/lgbtics (Dto.kt, Filters.kt, Lgbtics.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.lgbtics",
        name: "Lgbtics",
        language: "en",
        origin: "https://lgbtics.com",
        base: "https://lgbtics.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            directory: "comic",
            route: "lgbtics",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
