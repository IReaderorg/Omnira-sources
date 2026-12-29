//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/tonizutoon (TonizuToon.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.tonizutoon",
        name: "TonizuToon",
        language: "tr",
        origin: "https://tonizu.top",
        base: "https://tonizu.top",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            title: "#manga-title",
            status: "",
            author: "",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
