//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/th/rankermanga (Filters.kt, RankerManga.kt) and lib-multisrc/zmanga.
use mihon_madara::{Guest, Profile, Site};
use mihon_zmanga::ZManga;

struct Provider;

impl Profile for Provider {
    type Family = ZManga;
    const SITE: Site = Site {
        id: "org.omnira.th.rankermanga",
        name: "Ranker-Manga",
        language: "th",
        origin: "https://www.ranker-manga.com",
        base: "https://www.ranker-manga.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        ZManga {
            ranker: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
