//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/novelcrow (NovelCrow.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.novelcrow",
        name: "NovelCrow",
        language: "en",
        origin: "https://novelcrow.com",
        base: "https://novelcrow.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            route: "novelcrow",
            mode: ChapterMode::MangaAjax,
            directory: "comic",
            genre: "comic-genre",
            author: "div.artist-content > a",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
