//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/hentai20lol (Hentai20Lol.kt) and lib-multisrc/yiimanga.
use mihon_madara::{Guest, Profile, Site};
use mihon_yiimanga::YiiManga;

struct Provider;

impl Profile for Provider {
    type Family = YiiManga;
    const SITE: Site = Site {
        id: "org.omnira.en.hentai20lol",
        name: "Hentai20 (Unoriginal)",
        language: "en",
        origin: "https://hentai20.lol",
        base: "https://hentai20.lol",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        YiiManga {
            path: "manga",
            search: "s",
            popular: "manga-lists",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
