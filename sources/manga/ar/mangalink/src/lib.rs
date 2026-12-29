//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/mangalink (Mangalink.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ar.mangalink",
        name: "مانجا لينك",
        language: "ar",
        origin: "https://link-manga.net",
        base: "https://link-manga.net",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaPage,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
