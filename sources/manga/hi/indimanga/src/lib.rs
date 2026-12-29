//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/hi/indimanga (IndiManga.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.hi.indimanga",
        name: "IndiManga",
        language: "hi",
        origin: "https://indimanga.in",
        base: "https://indimanga.in",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            route: "indimanga",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
