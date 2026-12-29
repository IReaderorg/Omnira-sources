//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/ero18x (Dto.kt, Ero18x.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.ero18x",
        name: "Ero18x",
        language: "en",
        origin: "https://ero18x.com",
        base: "https://ero18x.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            home_archive: true,
            pages: ".reading-content img.wp-manga-chapter-img",
            route: "ero18x",
            summary: "div.post-content_item div.summary-container",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
