//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/dragontea (DragonTea.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.dragontea",
        name: "DragonTea",
        language: "en",
        origin: "https://dragontea.ink",
        base: "https://dragontea.ink",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "novel",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
