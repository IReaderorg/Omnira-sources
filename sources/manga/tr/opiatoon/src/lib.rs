//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/opiatoon (Opiatoon.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.opiatoon",
        name: "Opiatoon",
        language: "tr",
        origin: "https://opiatoon.shop",
        base: "https://opiatoon.shop",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            chapter_link: "li > a",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
