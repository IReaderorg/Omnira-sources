//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/gourmetscans (GourmetScans.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.gourmetscans",
        name: "Gourmet Scans",
        language: "en",
        origin: "https://gourmetsupremacy.com",
        base: "https://gourmetsupremacy.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "project",
            genre: "genre",
            template: "wp-manga/content/content-archive",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
