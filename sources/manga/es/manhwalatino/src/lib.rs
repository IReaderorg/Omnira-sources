//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/manhwalatino (ManhwaLatino.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.manhwalatino",
        name: "Manhwa-Latino",
        language: "es",
        origin: "https://manhwa-latino.com",
        base: "https://manhwa-latino.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            search_paging: false,
            status: "",
            chapter_link: "div.mini-letters > a",
            pages: "div.page-break img.wp-manga-chapter-img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
