//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/toongodcc (ToonGodCc.kt) and lib-multisrc/yiimanga.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimanga::YiiManga;

struct Provider;

impl Profile for Provider {
    type Family = YiiManga;
    const SITE: Site = Site {
        id: "org.omnira.en.toongodcc",
        name: "ToonGod (Unoriginal)",
        language: "en",
        origin: "https://toongod.cc",
        base: "https://toongod.cc",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiManga {
            path: "webtoon",
            search: "s",
            popular: "webtoons",
            short_genre: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
