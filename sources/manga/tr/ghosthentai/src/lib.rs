//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/ghosthentai (GhosToon.kt) and lib-multisrc/madara.
//! Upstream Mihon IDs (attribution only): 8123244641427878412.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.ghosthentai",
        name: "GhosToon",
        language: "tr",
        origin: "https://ghostoon.com",
        base: "https://ghostoon.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            search_rows: "div.page-item-detail, .manga__item, .c-tabs-item__content",
            pages: "div.page-break img.wp-manga-chapter-img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
