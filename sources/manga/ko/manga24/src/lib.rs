//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ko/manga24 (Manga24.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ko.manga24",
        name: "망가24",
        language: "ko",
        origin: "https://ko.manga24.net",
        base: "https://ko.manga24.net",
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
