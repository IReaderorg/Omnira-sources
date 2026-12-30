//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/ragnarokscanlation (RagnarokScanlation.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.ragnarokscanlation",
        name: "Ragnarok Scanlation",
        language: "es",
        origin: "https://ragnarokscanlation.org",
        base: "https://ragnarokscanlation.org",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "series",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
