//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/manga3asq (Manga3asq.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ar.manga3asq",
        name: "مانجا العاشق",
        language: "ar",
        origin: "https://3asq.online",
        base: "https://3asq.online",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjaxPaginated,
            link: "div.post-title a:not([target])",
            chapter_date: "span.chapter-release-date .timediff",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
