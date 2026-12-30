//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/flowermanga (FlowerMangaDotNet.kt) and lib-multisrc/madara.
//! Upstream Mihon IDs (attribution only): 2421010180391442293.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.flowermanga",
        name: "FlowerManga.net",
        language: "pt-BR",
        origin: "https://flowermangas.net",
        base: "https://flowermangas.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            chapter_date: ".chapter-release-date .timediff",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
