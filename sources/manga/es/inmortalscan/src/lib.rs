//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/inmortalscan (InmortalScan.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.inmortalscan",
        name: "Inmortal Scan",
        language: "es",
        origin: "https://scan-inmortal.com",
        base: "https://scan-inmortal.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "mg",
            title: "h1",
            status: "span.scanim-series-status",
            summary: "div.scanim-series-description p:not(.scanim-seo-info p)",
            cover: "div.scanim-series-cover img",
            genres: "a[href*='manga-genre']",
            chapters: "li.wp-manga-chapter:not(.premium-block)",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
