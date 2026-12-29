//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/manhwagalaxy (ManhwaGalaxy.kt) and lib-multisrc/yiimanga.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimanga::YiiManga;

struct Provider;

impl Profile for Provider {
    type Family = YiiManga;
    const SITE: Site = Site {
        id: "org.omnira.en.manhwagalaxy",
        name: "ManhwaGalaxy",
        language: "en",
        origin: "https://manhwagalaxy.com",
        base: "https://manhwagalaxy.com",
        nsfw: true,
        latest: false,
    };

    fn reader() -> Self::Family {
        YiiManga {
            path: "manhwa",
            search: "q",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
