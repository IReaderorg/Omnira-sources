//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/cucumbermanga (CucumberManga.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.cucumbermanga",
        name: "Cucumber Manga",
        language: "en",
        origin: "https://cucumbermanga.com",
        base: "https://cucumbermanga.com",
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
