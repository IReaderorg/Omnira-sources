//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/it/animeshinigami (AnimeShinigami.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.it.animeshinigami",
        name: "AnimeShinigami",
        language: "it",
        origin: "https://www.animeshinigami.com",
        base: "https://www.animeshinigami.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
