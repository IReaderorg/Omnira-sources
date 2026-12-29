//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/mangascantrad (MangaScantrad.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.fr.mangascantrad",
        name: "Manga-Scantrad",
        language: "fr",
        origin: "https://manga-scantrad.com",
        base: "https://manga-scantrad.com",
        nsfw: true,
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
