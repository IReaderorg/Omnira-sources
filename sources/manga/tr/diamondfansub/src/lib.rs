//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/diamondfansub (DiamondFansub.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.diamondfansub",
        name: "DiamondFansub",
        language: "tr",
        origin: "https://diamondfansub.com",
        base: "https://diamondfansub.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "seri",
            author: ".manga-authors",
            summary: ".manga-info",
            chapter_date: ".chapter-release-date .timediff",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
