//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/topmanhua (TopManhua.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.topmanhua",
        name: "Top Manhua",
        language: "en",
        origin: "https://mangatop.org",
        base: "https://mangatop.org",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjaxPaginated,
            directory: "series",
            manga_only: false,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
