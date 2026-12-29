//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/webtoonscan (WebtoonScan.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.webtoonscan",
        name: "WebtoonScan",
        language: "en",
        origin: "https://webtoonscan.org",
        base: "https://webtoonscan.org",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::AdminAjaxGetChapters,
            directory: "manhwa",
            genre: "genre",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
