//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/lilymanga (LilyManga.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.lilymanga",
        name: "Lily Manga",
        language: "en",
        origin: "https://lilymanga.net",
        base: "https://lilymanga.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            directory: "gl",
            genre: "gl-genre",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
