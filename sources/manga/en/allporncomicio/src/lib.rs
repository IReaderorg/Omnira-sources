//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/allporncomicio (AllPornComicIo.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.allporncomicio",
        name: "AllPornComic.io",
        language: "en",
        origin: "https://allporncomic.io",
        base: "https://allporncomic.io",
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
