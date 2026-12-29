//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/kissmangain (KissmangaIn.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.kissmangain",
        name: "Kissmanga.in",
        language: "en",
        origin: "https://kissmanga.in",
        base: "https://kissmanga.in",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "kissmanga",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
