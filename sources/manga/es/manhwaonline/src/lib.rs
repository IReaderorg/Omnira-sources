//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/manhwaonline (ManhwaOnline.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.manhwaonline",
        name: "ManhwaOnline",
        language: "es",
        origin: "https://manhwa-online.com",
        base: "https://manhwa-online.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            title: "div.post-title h1",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
