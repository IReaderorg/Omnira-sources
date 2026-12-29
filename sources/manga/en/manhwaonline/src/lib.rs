//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/manhwaonline (ManhwaOnline.kt) and lib-multisrc/yiimanga.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimanga::YiiManga;

struct Provider;

impl Profile for Provider {
    type Family = YiiManga;
    const SITE: Site = Site {
        id: "org.omnira.en.manhwaonline",
        name: "ManhwaOnline",
        language: "en",
        origin: "https://manhwaonline.org",
        base: "https://manhwaonline.org",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiManga {
            path: "manga",
            search: "s",
            popular: "webtoons",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
