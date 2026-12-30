//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/id/mangapoi (Mangapoi.kt) and lib-multisrc/zmanga.
use mihon_madara::{Guest, Profile, Site};
use mihon_zmanga::ZManga;

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = ZManga;
    const SITE: Site = Site {
        id: "org.omnira.id.mangapoi",
        name: "Mangapoi",
        language: "id",
        origin: "https://mangapoi.io",
        base: "https://mangapoi.io",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        ZManga {
            poi: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
