//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/id/klikmanga (KlikManga.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.id.klikmanga",
        name: "KlikManga",
        language: "id",
        origin: "https://klikmanga.org",
        base: "https://klikmanga.org",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "daftar-komik",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
