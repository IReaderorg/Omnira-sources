//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/mangafree (Eggplants.kt) and lib-multisrc/madara.
//! Upstream Mihon IDs (attribution only): 3386549954655095711.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.mangafree",
        name: "Eggplants",
        language: "en",
        origin: "https://eggplants.net",
        base: "https://eggplants.net",
        nsfw: true,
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
