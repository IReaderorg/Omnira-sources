//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/toonizy (Toonizy.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.toonizy",
        name: "Toonizy",
        language: "en",
        origin: "https://toonizy.com",
        base: "https://toonizy.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "webtoon",
            title: ".post-content h3",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
