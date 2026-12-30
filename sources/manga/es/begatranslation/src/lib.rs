//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/begatranslation (BegaTranslation.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.begatranslation",
        name: "Bega Translation",
        language: "es",
        origin: "https://begatranslation.com",
        base: "https://begatranslation.com",
        nsfw: true,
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
