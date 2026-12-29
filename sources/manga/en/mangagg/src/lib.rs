//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/mangagg (MangaGG.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.mangagg",
        name: "MangaGG",
        language: "en",
        origin: "https://mangagg.com",
        base: "https://mangagg.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjaxPaginated,
            directory: "comic",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
