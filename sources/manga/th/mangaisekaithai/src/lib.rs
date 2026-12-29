//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/th/mangaisekaithai (MangaIsekaiThai.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.th.mangaisekaithai",
        name: "MangaIsekaiThai",
        language: "th",
        origin: "https://www.mangaisekaithai.net",
        base: "https://www.mangaisekaithai.net",
        nsfw: true,
        latest: false,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            route: "mangaisekaithai",
            pages: ".reading-content img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
