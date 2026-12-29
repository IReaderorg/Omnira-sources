//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/webtoonxyz (WebtoonXYZ.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.webtoonxyz",
        name: "WebtoonXYZ",
        language: "en",
        origin: "https://www.webtoon.xyz",
        base: "https://www.webtoon.xyz",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "read",
            genre: "webtoon-genre",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
