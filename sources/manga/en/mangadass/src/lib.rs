//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/mangadass (MangaDass.kt) and lib-multisrc/yiimadara.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimadara::YiiMadara;

struct Provider;

impl Profile for Provider {
    type Family = YiiMadara;
    const SITE: Site = Site {
        id: "org.omnira.en.mangadass",
        name: "Manga Dass",
        language: "en",
        origin: "https://mangadass.com",
        base: "https://mangadass.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiMadara {
            path: "manga",
            directory: "manga",
            raw: "raw-manhwa",
            completed: true,
            search: "q",
            show_raw: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
