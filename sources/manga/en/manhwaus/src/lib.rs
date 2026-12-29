//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/manhwaus (ManhwaUS.kt) and lib-multisrc/yiimadara.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimadara::YiiMadara;

struct Provider;

impl Profile for Provider {
    type Family = YiiMadara;
    const SITE: Site = Site {
        id: "org.omnira.en.manhwaus",
        name: "ManhwaUS",
        language: "en",
        origin: "https://manhwaus.net",
        base: "https://manhwaus.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiMadara {
            path: "webtoon",
            directory: "webtoons",
            raw: "raw",
            completed: true,
            search: "s",
            slash: true,
            page_segment: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
