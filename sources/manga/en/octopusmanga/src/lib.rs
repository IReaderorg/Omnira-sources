//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/octopusmanga (OctopusManga.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.octopusmanga",
        name: "OctopusManga",
        language: "en",
        origin: "https://octopusmanga.com",
        base: "https://octopusmanga.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            template: "wp-manga/content/content-archive",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
