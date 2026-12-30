//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/hadesnofansub (HadesNoFansub.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.hadesnofansub",
        name: "Hades no Fansub",
        language: "es",
        origin: "https://lectorhades.latamtoon.com",
        base: "https://lectorhades.latamtoon.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "tmo",
            status: "",
            tags: "div.tags-content a.notUsed",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
