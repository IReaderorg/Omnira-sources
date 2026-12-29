//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/manhwaddict (Manhwaddict.kt) and lib-multisrc/yiimanga.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimanga::YiiManga;

struct Provider;

impl Profile for Provider {
    type Family = YiiManga;
    const SITE: Site = Site {
        id: "org.omnira.en.manhwaddict",
        name: "Manhwaddict",
        language: "en",
        origin: "https://manhwaddict.com",
        base: "https://manhwaddict.com",
        nsfw: true,
        latest: false,
    };

    fn reader() -> Self::Family {
        YiiManga {
            path: "manga",
            search: "q",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
