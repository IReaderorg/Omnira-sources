//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ja/kmansin09 (Kmansin09.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ja.kmansin09",
        name: "Kmansin09",
        language: "ja",
        origin: "https://kmansin09.top",
        base: "https://kmansin09.top",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
