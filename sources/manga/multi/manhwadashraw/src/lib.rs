//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/all/manhwadashraw (ManhwaDashRaw.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.multi.manhwadashraw",
        name: "Manhwa-raw",
        language: "multi",
        origin: "https://manhwa-raw.com",
        base: "https://manhwa-raw.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            home_archive: true,
            status: "",
            pages: ".reading-content img.wp-manga-chapter-img",
            route: "manhwadashraw",
            summary: "div.post-content_item div.summary-container",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
