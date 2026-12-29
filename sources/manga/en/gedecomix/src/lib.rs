//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/gedecomix (GEDEComix.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.gedecomix",
        name: "GEDE Comix",
        language: "en",
        origin: "https://gedecomix.com",
        base: "https://gedecomix.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "porncomic",
            genre: "comics-genre",
            title: ".mc-hero__title",
            status: ".mc-hero__chips .mc-tag--status",
            author: ".mc-terms a[href*='/comics-author/']",
            artist: ".mc-terms a[href*='/comics-artist/']",
            summary: ".mc-summary__text",
            cover: ".mc-hero__cover img",
            genres: ".mc-terms a[href*='/comics-genre/']",
            tags: ".mc-terms a[href*='/comics-tag/']",
            chapter_date: "span.chapter-release-date .timediff",
            pages: ".mc-rpage img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
